//! Der Server von außen: echte Verbindungen über das Netz.

use std::net::SocketAddr;
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};
use tokio_util::sync::CancellationToken;
use werwolf::config::Config;
use werwolf::server;

const PATIENCE: Duration = Duration::from_secs(5);
const ALLOWED: &str = "http://localhost:5173";

struct Server {
    address: SocketAddr,
    shutdown: CancellationToken,
    task: JoinHandle<std::io::Result<()>>,
}

async fn server_with(change: impl FnOnce(&mut Config)) -> Server {
    let mut config = Config::from_lookup(|_| None).expect("Vorgaben sind gültig");
    change(&mut config);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("freier Port");
    let address = listener.local_addr().expect("Adresse");
    let shutdown = CancellationToken::new();
    let task = tokio::spawn(server::serve(listener, config, shutdown.clone()));
    Server {
        address,
        shutdown,
        task,
    }
}

async fn start_server() -> Server {
    server_with(|_| {}).await
}

struct Phone(WebSocketStream<MaybeTlsStream<TcpStream>>);

impl Server {
    async fn connect_with(&self, headers: &[(&'static str, &str)]) -> Result<Phone, Error> {
        let mut request = format!("ws://{}/ws", self.address).into_client_request()?;
        for (name, value) in headers {
            request
                .headers_mut()
                .insert(*name, value.parse().expect("gültige Kopfzeile"));
        }
        Ok(Phone(connect_async(request).await?.0))
    }

    async fn connect(&self) -> Phone {
        self.connect_with(&[]).await.expect("Verbindung")
    }

    async fn http_get(&self, path: &str, origin: &str) -> String {
        let mut stream = TcpStream::connect(self.address).await.expect("Verbindung");
        let request = format!(
            "GET {path} HTTP/1.1\r\nHost: {}\r\nOrigin: {origin}\r\nConnection: close\r\n\r\n",
            self.address
        );
        stream.write_all(request.as_bytes()).await.expect("senden");
        let mut response = String::new();
        stream.read_to_string(&mut response).await.expect("lesen");
        response.to_ascii_lowercase()
    }
}

impl Phone {
    async fn send(&mut self, message: Value) {
        self.send_raw(Message::text(message.to_string())).await;
    }

    async fn send_raw(&mut self, message: Message) {
        self.0.send(message).await.expect("senden");
    }

    async fn next(&mut self) -> Value {
        let message = timeout(PATIENCE, self.0.next())
            .await
            .expect("Antwort kommt")
            .expect("Verbindung offen")
            .expect("lesbar");
        serde_json::from_str(message.to_text().expect("Text")).expect("JSON")
    }

    /// Überspringt andere Nachrichten, bis eine dieser Art kommt.
    async fn expect(&mut self, kind: &str) -> Value {
        loop {
            let message = self.next().await;
            if message["type"] == kind {
                return message;
            }
            assert_ne!(message["type"], "error", "unerwarteter Fehler: {message}");
        }
    }

    /// Wartet auf das Ende der Verbindung und liefert den Grund, falls der Server einen nennt.
    async fn closed(&mut self) -> Option<CloseCode> {
        loop {
            let next = timeout(PATIENCE, self.0.next()).await.expect("Verbindung endet");
            match next {
                Some(Ok(Message::Close(frame))) => return frame.map(|f| f.code),
                Some(Ok(_)) => {}
                Some(Err(_)) | None => return None,
            }
        }
    }

    /// Erstellt einen Raum und liefert Code und Geheimnis.
    async fn create(&mut self, name: &str) -> (String, String) {
        self.send(json!({"type": "create", "name": name})).await;
        self.joined().await
    }

    async fn join(&mut self, code: &str, name: &str) -> (String, String) {
        self.send(json!({"type": "join", "code": code, "name": name})).await;
        self.joined().await
    }

    async fn joined(&mut self) -> (String, String) {
        let joined = self.expect("joined").await;
        let text = |field: &str| joined[field].as_str().expect("Text").to_owned();
        let result = (text("code"), text("secret"));
        self.expect("state").await;
        result
    }
}

#[tokio::test]
async fn health_antwortet_und_erlaubt_nur_bekannte_seiten() {
    let server = start_server().await;
    let allowed = server.http_get("/health", ALLOWED).await;
    assert!(allowed.starts_with("http/1.1 200"));
    assert!(allowed.ends_with("ok"));
    assert!(allowed.contains(&format!("access-control-allow-origin: {ALLOWED}")));
    let foreign = server.http_get("/health", "http://evil.example").await;
    assert!(!foreign.contains("access-control-allow-origin"));
}

#[tokio::test]
async fn nur_erlaubte_seiten_duerfen_verbinden() {
    let server = start_server().await;
    server.connect_with(&[("origin", ALLOWED)]).await.unwrap();
    // Ohne Origin, wie eine App
    server.connect_with(&[]).await.unwrap();
    let refused = server.connect_with(&[("origin", "http://evil.example")]).await;
    assert!(matches!(refused, Err(Error::Http(response)) if response.status() == 403));
}

#[tokio::test]
async fn raum_erstellen_beitreten_und_gemeinsamer_stand() {
    let server = start_server().await;
    let mut anna = server.connect().await;
    let (code, _) = anna.create("Anna").await;
    let mut ben = server.connect().await;
    // Der Code darf klein und mit Leerzeichen eingetippt werden
    ben.join(&format!(" {} ", code.to_lowercase()), "Ben").await;
    let state = anna.expect("state").await["state"].clone();
    assert_eq!(state["code"], code.as_str());
    assert_eq!(state["phase"], "LOBBY");
    assert_eq!(state["game"], "IMPOSTOR");
    assert_eq!(state["players"][1]["name"], "Ben");
    assert_eq!(state["hostId"], "p1");
    assert_eq!(state["you"]["host"], true);
    // Leere Felder gehen als null mit, so erwartet es die App
    assert!(state.as_object().expect("Objekt").contains_key("impostor"));
    assert!(state["impostor"].is_null());
    anna.send(json!({"type": "ping"})).await;
    anna.expect("pong").await;
}

#[tokio::test]
async fn wer_die_verbindung_verliert_ist_offline_und_kommt_zurueck() {
    let server = start_server().await;
    let mut anna = server.connect().await;
    let (code, _) = anna.create("Anna").await;
    let mut ben = server.connect().await;
    let (_, secret) = ben.join(&code, "Ben").await;
    anna.expect("state").await;
    drop(ben);
    assert_eq!(anna.expect("state").await["state"]["players"][1]["connected"], false);
    let mut back = server.connect().await;
    back.send(json!({"type": "rejoin", "code": code, "secret": secret}))
        .await;
    back.joined().await;
    assert_eq!(anna.expect("state").await["state"]["players"][1]["connected"], true);
}

#[tokio::test]
async fn kicken_und_verlassen() {
    let server = start_server().await;
    let mut anna = server.connect().await;
    let (code, _) = anna.create("Anna").await;
    let mut ben = server.connect().await;
    ben.join(&code, "Ben").await;
    anna.send(json!({"type": "kick", "targetId": "p2"})).await;
    ben.expect("kicked").await;
    ben.send(json!({"type": "setReady", "ready": true})).await;
    assert_eq!(ben.next().await["key"], "error.noRoom");
    anna.send(json!({"type": "leave"})).await;
    anna.expect("left").await;
    // Der leere Raum ist weg
    ben.send(json!({"type": "join", "code": code, "name": "Ben"})).await;
    assert_eq!(ben.next().await["key"], "error.rooms.unknown");
}

#[tokio::test]
async fn fehler_kommen_in_der_sprache_des_handys() {
    let server = start_server().await;
    let mut phone = server.connect().await;

    phone.send_raw(Message::text("kein json")).await;
    let unreadable = phone.next().await;
    assert_eq!(unreadable["message"], "Da ist etwas schiefgelaufen.");
    assert!(unreadable.get("key").is_none());

    phone.send(json!({"type": "tanzen"})).await;
    let unknown = phone.next().await;
    assert_eq!(unknown["key"], "error.unknownAction");
    assert_eq!(unknown["message"], "Unbekannte Aktion: tanzen");

    phone.send(json!({"type": "selectGame", "game": "SCHACH"})).await;
    assert_eq!(phone.next().await["key"], "error.unknownGame");

    phone.send(json!({"type": "setPlayerLimit"})).await;
    assert_eq!(phone.next().await["key"], "error.room.playerLimitMissing");

    phone.send(json!({"type": "setLanguage", "language": "en"})).await;
    phone.send(json!({"type": "start"})).await;
    let english = phone.next().await;
    assert_eq!(english["key"], "error.noRoom");
    assert_eq!(
        english["message"],
        werwolf::i18n::Text::new("error.noRoom").in_language(werwolf::i18n::Language::En)
    );
}

#[tokio::test]
async fn die_sprache_gilt_ab_dem_erstellen_beitreten_und_wiedereinsteigen() {
    let server = start_server().await;
    let first_game = |message: &Value| message["state"]["games"][0]["name"].clone();

    let mut anna = server.connect().await;
    anna.send(json!({"type": "create", "name": "Anna", "language": "en"}))
        .await;
    let code = anna.expect("joined").await["code"].clone();
    assert_eq!(first_game(&anna.expect("state").await), "Werewolf");

    let mut ben = server.connect().await;
    ben.send(json!({"type": "join", "code": code, "name": "Ben", "language": "en"}))
        .await;
    let secret = ben.expect("joined").await["secret"].clone();
    assert_eq!(first_game(&ben.expect("state").await), "Werewolf");

    let mut back = server.connect().await;
    back.send(json!({"type": "rejoin", "code": code, "secret": secret, "language": "de"}))
        .await;
    back.expect("joined").await;
    assert_eq!(first_game(&back.expect("state").await), "Werwolf");
}

#[tokio::test]
async fn impostor_wort_stufe_kommt_an_und_aeltere_apps_bekommen_mittel() {
    let server = start_server().await;
    let mut anna = server.connect().await;
    anna.create("Anna").await;
    let options = |extra: Value| {
        let mut message = json!({"type": "setImpostorOptions", "impostorCount": 1, "randomStartPlayer": true});
        message
            .as_object_mut()
            .expect("Objekt")
            .extend(extra.as_object().expect("Objekt").clone());
        message
    };
    anna.send(options(json!({"impostorWordDistance": "any"}))).await;
    let state = anna.expect("state").await["state"].clone();
    assert_eq!(state["impostorSettings"]["impostorWordDistance"], "any");
    // Ältere Apps kennen nur das Häkchen „zufällig aus der Kategorie“
    anna.send(options(json!({"randomImpostorWord": true}))).await;
    let state = anna.expect("state").await["state"].clone();
    assert_eq!(state["impostorSettings"]["impostorWordDistance"], "category");
    assert_eq!(state["impostorSettings"]["randomImpostorWord"], true);
}

#[tokio::test]
async fn nachricht_ohne_art_ist_eine_unbekannte_aktion() {
    let server = start_server().await;
    let mut phone = server.connect().await;
    phone.send(json!({"name": "Anna"})).await;
    assert_eq!(phone.next().await["key"], "error.unknownAction");
}

#[tokio::test]
async fn schliesst_das_handy_bestaetigt_der_server() {
    let server = start_server().await;
    let mut phone = server.connect().await;
    phone.0.close(None).await.expect("Schließen senden");
    let reply = timeout(PATIENCE, phone.0.next()).await.expect("Antwort kommt");
    assert!(matches!(reply, Some(Ok(Message::Close(_)))), "{reply:?}");
}

#[tokio::test]
async fn fehlgeschlagenes_erstellen_hinterlaesst_keinen_raum() {
    let server = server_with(|config| config.max_rooms_per_address = 1).await;
    let mut phone = server.connect().await;
    phone.send(json!({"type": "create", "name": "  "})).await;
    assert_eq!(phone.next().await["key"], "error.name.empty");
    phone.create("Anna").await;
}

#[tokio::test]
async fn raumlimit_gilt_pro_adresse_hinter_dem_proxy() {
    let server = server_with(|config| {
        config.max_rooms_per_address = 1;
        config.client_ip_header = Some("x-forwarded-for".parse().expect("Name"));
    })
    .await;
    let from = |address: &'static str| [("x-forwarded-for", address)];
    let mut first = server.connect_with(&from("1.1.1.1, 10.0.0.1")).await.expect("offen");
    first.create("Anna").await;
    let mut second = server.connect_with(&from("1.1.1.1")).await.expect("offen");
    second.send(json!({"type": "create", "name": "Ben"})).await;
    assert_eq!(second.next().await["key"], "error.rooms.tooManyFromAddress");
    let mut other = server.connect_with(&from("2.2.2.2")).await.expect("offen");
    other.create("Cem").await;
}

#[tokio::test]
async fn nennt_der_proxy_keine_adresse_teilen_sich_nicht_alle_ein_limit() {
    let server = server_with(|config| {
        config.max_rooms_per_address = 1;
        config.client_ip_header = Some("cf-connecting-ip".parse().expect("Name"));
    })
    .await;
    let mut anna = server.connect().await;
    anna.create("Anna").await;
    let mut ben = server.connect().await;
    ben.create("Ben").await;
}

#[tokio::test]
async fn zu_viele_verbindungen_werden_abgelehnt() {
    let server = server_with(|config| config.max_connections_per_address = 1).await;
    let mut first = server.connect().await;
    first.create("Anna").await;
    assert_eq!(server.connect().await.closed().await, Some(CloseCode::Again));
    first.send(json!({"type": "ping"})).await;
    first.expect("pong").await;
}

#[tokio::test]
async fn zu_viele_nachrichten_schliessen_die_verbindung() {
    let server = server_with(|config| config.max_messages_per_second = 3).await;
    let mut phone = server.connect().await;
    for _ in 0..4 {
        phone.send(json!({"type": "ping"})).await;
    }
    assert_eq!(phone.closed().await, Some(CloseCode::Policy));
}

#[tokio::test]
async fn raumcodes_raten_schliesst_die_verbindung() {
    let server = start_server().await;
    let mut phone = server.connect().await;
    for _ in 0..10 {
        phone
            .send(json!({"type": "join", "code": "0000", "name": "Anna"}))
            .await;
        assert_eq!(phone.next().await["key"], "error.rooms.unknown");
    }
    assert_eq!(phone.closed().await, Some(CloseCode::Policy));
}

#[tokio::test]
async fn zu_grosse_nachrichten_beenden_die_verbindung() {
    let server = start_server().await;
    let mut phone = server.connect().await;
    phone.send(json!({"type": "create", "name": "x".repeat(9000)})).await;
    phone.closed().await;
}

#[tokio::test]
async fn binaere_nachrichten_beenden_die_verbindung() {
    let server = start_server().await;
    let mut phone = server.connect().await;
    phone.send_raw(Message::binary(vec![1, 2, 3])).await;
    phone.closed().await;
}

#[tokio::test]
async fn stille_verbindungen_werden_beendet() {
    let server = server_with(|config| config.idle_timeout = Duration::from_millis(200)).await;
    server.connect().await.closed().await;
}

#[tokio::test]
async fn beim_herunterfahren_werden_verbindungen_ordentlich_geschlossen() {
    let server = start_server().await;
    let mut phone = server.connect().await;
    phone.create("Anna").await;
    server.shutdown.cancel();
    assert_eq!(phone.closed().await, Some(CloseCode::Away));
    drop(phone);
    timeout(PATIENCE, server.task)
        .await
        .expect("Server endet")
        .expect("ohne Panic")
        .expect("ohne Fehler");
}
