//! Eine WebSocket-Verbindung: liest die Nachrichten des Handys und schreibt die Warteschlange hinaus.

use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::panic::{AssertUnwindSafe, resume_unwind};
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{FutureExt, SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tracing::{debug, warn};

use super::AppState;
use super::hub::{ConnectionId, Outbound};

/// So viele Nachrichten dürfen auf eine langsame Verbindung warten.
const OUTBOX_CAPACITY: usize = 64;
/// Vorgabe wären je 128 KB, ein paar tausend leere Verbindungen füllten damit den Speicher des Servers.
const SOCKET_BUFFER_BYTES: usize = 8 * 1024;
const SEND_TIMEOUT: Duration = Duration::from_secs(5);
/// So lange darf das Handy brauchen, um das Schließen zu bestätigen.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(1);

type Sink = SplitSink<WebSocket, Message>;
type Stream = SplitStream<WebSocket>;

pub(super) async fn upgrade(
    State(state): State<AppState>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    // Ohne Origin-Kopfzeile kommt keine Webseite, sondern z. B. eine App. Das ist gewollt erlaubt.
    if let Some(origin) = headers.get(header::ORIGIN)
        && !origin.to_str().is_ok_and(|origin| state.config.allows_origin(origin))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let address = client_address(&state, &headers, remote);
    let limit = state.config.max_message_bytes;
    ws.max_message_size(limit)
        .max_frame_size(limit)
        .read_buffer_size(SOCKET_BUFFER_BYTES)
        .write_buffer_size(SOCKET_BUFFER_BYTES)
        .on_upgrade(move |socket| {
            let tracker = state.tracker.clone();
            tracker.track_future(serve_connection(state, socket, address))
        })
}

/// Hinter einem Proxy steht die echte Adresse in einer Kopfzeile. Fehlt sie dort, ist die Adresse unbekannt:
/// Die des Proxys zu nehmen hieße, dass sich alle Spieler ein Limit teilen und einander aussperren.
fn client_address(state: &AppState, headers: &HeaderMap, remote: SocketAddr) -> Option<String> {
    let Some(name) = &state.config.client_ip_header else {
        return Some(limited_address(remote.ip()));
    };
    let address = headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .and_then(|first| first.trim().parse().ok())
        .map(limited_address);
    if address.is_none() {
        warn!(header = %name, "Keine gültige Adresse in der Kopfzeile, die Limits pro Adresse greifen nicht");
    }
    address
}

/// Ein Anschluss bekommt bei IPv6 ein ganzes /64-Netz, also zählt nur dessen Anfang. Sonst hätte ein Skript
/// beliebig viele Adressen.
fn limited_address(address: IpAddr) -> String {
    match address.to_canonical() {
        IpAddr::V4(address) => address.to_string(),
        IpAddr::V6(address) => {
            let network = address.to_bits() & (u128::MAX << 64);
            format!("{}/64", Ipv6Addr::from_bits(network))
        }
    }
}

async fn serve_connection(state: AppState, socket: WebSocket, address: Option<String>) {
    let (mut sink, mut stream) = socket.split();
    let (outbox, queue) = mpsc::channel(OUTBOX_CAPACITY);
    let Some(id) = state.hub().connect(address, outbox) else {
        warn!("Verbindung abgelehnt, zu viele sind offen");
        return close(&mut sink, close_code::AGAIN).await;
    };

    // Endet das Schreiben (Verbindung zu, Missbrauch, zu langsam), endet auch das Lesen und umgekehrt
    let conversation = async {
        tokio::select! {
            () = write(sink, queue, &state) => {
                // Dem Handy Zeit geben, das Schließen zu bestätigen
                let drain = async { while let Some(Ok(_)) = stream.next().await {} };
                if timeout(CLOSE_TIMEOUT, drain).await.is_err() {
                    debug!("Schließen wurde nicht bestätigt");
                }
            }
            () = read(&mut stream, id, &state) => {}
        }
    };
    // Auch nach einem Panic abmelden, sonst zählt die tote Verbindung für immer mit
    let result = AssertUnwindSafe(conversation).catch_unwind().await;
    let timer = state.hub().disconnect(id);
    if let Some(timer) = timer {
        state.schedule(timer);
    }
    if let Err(panic) = result {
        resume_unwind(panic);
    }
}

async fn read(stream: &mut Stream, id: ConnectionId, state: &AppState) {
    // Stille Verbindungen beendet der Server selbst, ebenso zu große Nachrichten (Fehler beim Lesen)
    while let Ok(Some(Ok(message))) = timeout(state.config.idle_timeout, stream.next()).await {
        match message {
            Message::Text(text) => {
                let timer = state.hub().handle_text(id, &text);
                if let Some(timer) = timer {
                    state.schedule(timer);
                }
            }
            Message::Binary(_) => return,
            // Nach `Close` weiterlesen: Erst dabei geht die Bestätigung hinaus, dann endet der Strom
            Message::Ping(_) | Message::Pong(_) | Message::Close(_) => {}
        }
    }
}

async fn write(mut sink: Sink, mut queue: mpsc::Receiver<Outbound>, state: &AppState) {
    loop {
        let outbound = tokio::select! {
            () = state.shutdown.cancelled() => {
                close(&mut sink, close_code::AWAY).await;
                return;
            }
            outbound = queue.recv() => outbound,
        };
        match outbound {
            Some(Outbound::Text(text)) => {
                if !send(&mut sink, Message::Text(text.into())).await {
                    return;
                }
            }
            Some(Outbound::CloseForAbuse) => return close(&mut sink, close_code::POLICY).await,
            // Der Hub hat die Warteschlange aufgegeben
            None => return close(&mut sink, close_code::AGAIN).await,
        }
    }
}

async fn close(sink: &mut Sink, code: u16) {
    let frame = CloseFrame {
        code,
        reason: "".into(),
    };
    send(sink, Message::Close(Some(frame))).await;
}

/// `false`, wenn die Verbindung nicht mehr nutzbar ist.
async fn send(sink: &mut Sink, message: Message) -> bool {
    match timeout(SEND_TIMEOUT, sink.send(message)).await {
        Ok(Ok(())) => true,
        Ok(Err(error)) => {
            debug!(%error, "Konnte Nachricht nicht senden");
            false
        }
        Err(_) => {
            debug!("Senden hat zu lange gedauert");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ein_ipv6_anschluss_zaehlt_als_eine_adresse() {
        let limited = |address: &str| limited_address(address.parse().expect("Adresse"));
        assert_eq!(limited("2001:db8:1:2:aaaa::1"), limited("2001:db8:1:2:bbbb::9"));
        assert_ne!(limited("2001:db8:1:2::1"), limited("2001:db8:1:3::1"));
        assert_eq!(limited("::ffff:1.2.3.4"), "1.2.3.4");
    }
}
