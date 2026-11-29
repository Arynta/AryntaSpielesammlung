//! Eine WebSocket-Verbindung: liest die Nachrichten des Handys und schreibt die Warteschlange hinaus.

use std::net::SocketAddr;
use std::time::Duration;

use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade, close_code};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tracing::debug;

use super::AppState;
use super::hub::{ConnectionId, Outbound};

/// So viele Nachrichten dürfen auf eine langsame Verbindung warten.
const OUTBOX_CAPACITY: usize = 64;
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
        .on_upgrade(move |socket| {
            let tracker = state.tracker.clone();
            tracker.track_future(serve_connection(state, socket, address))
        })
}

/// Hinter einem Proxy steht die echte Adresse in einer Kopfzeile. Genommen wird der erste Eintrag: Ist er
/// gefälscht, greift nur das Raumlimit nicht. Der letzte Eintrag könnte dagegen die Adresse des Proxys
/// sein, dann teilten sich alle Spieler ein Limit.
fn client_address(state: &AppState, headers: &HeaderMap, remote: SocketAddr) -> String {
    state
        .config
        .client_ip_header
        .as_ref()
        .and_then(|name| headers.get(name)?.to_str().ok())
        .and_then(|forwarded| forwarded.split(',').next())
        .map(str::trim)
        .filter(|address| !address.is_empty())
        .map_or_else(|| remote.ip().to_string(), str::to_owned)
}

async fn serve_connection(state: AppState, socket: WebSocket, address: String) {
    let (sink, mut stream) = socket.split();
    let (outbox, queue) = mpsc::channel(OUTBOX_CAPACITY);
    let id = state.hub().connect(address, outbox);

    // Endet das Schreiben (Verbindung zu, Missbrauch, zu langsam), endet auch das Lesen und umgekehrt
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
    state.hub().disconnect(id);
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
