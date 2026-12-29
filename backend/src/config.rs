//! Alle Einstellungen des Servers. Hier und nur hier stehen die Vorgaben, Umgebungsvariablen
//! überschreiben sie.

use std::collections::HashSet;
use std::time::Duration;

use axum::http::HeaderName;

use crate::game::GameType;

const DEFAULT_ALLOWED_ORIGINS: &str = "http://localhost:5173,http://127.0.0.1:5173";
const DEFAULT_LOCKED_GAMES: &str = "GEO_BINGO";

#[derive(Debug, thiserror::Error)]
#[error("ungültiger Wert in {name}: {value:?}")]
pub struct ConfigError {
    name: &'static str,
    value: String,
}

/// So viele Versuche auf einmal, danach kommt nach jeder `refill`-Zeit einer dazu.
#[derive(Debug, Clone, Copy)]
pub struct RateLimit {
    pub limit: u32,
    pub refill: Duration,
}

#[derive(Debug, Clone)]
pub struct Config {
    /// `PORT`. Render gibt den Port darüber vor.
    pub port: u16,
    /// `ALLOWED_ORIGINS`: von welchen Seiten aus sich das Frontend verbinden darf, kommagetrennt. `*` steht
    /// für beliebige Zeichen.
    pub allowed_origins: Vec<String>,
    /// `LOCKED_GAMES`: Spiele, die in der Lobby mit "Bald verfügbar" gesperrt sind. Leer schaltet alle frei.
    pub locked_games: HashSet<GameType>,
    /// `STREET_VIEW_DAILY_LIMIT`: Google-Street-View-Viewer pro Tag, 0 = nur Mapillary. Google schenkt
    /// 5.000 im Monat, 150 am Tag bleiben darunter (docs/entscheidungen.md).
    pub street_view_daily_limit: u32,
    /// `CLIENT_IP_HEADER`: Kopfzeile mit der echten Adresse hinter einem Proxy, ohne Wert gilt die Adresse der
    /// Verbindung. Es muss eine sein, die der Proxy selbst setzt: auf Render `CF-Connecting-IP`. Den ersten
    /// Eintrag in `X-Forwarded-For` kann dort jeder fälschen.
    pub client_ip_header: Option<HeaderName>,
    /// `MAX_MESSAGES_PER_SECOND`. Dieses und die folgenden Limits schützen gegen Skripte
    /// (docs/entscheidungen.md).
    pub max_messages_per_second: u32,
    pub max_unknown_codes: u32,
    /// Gilt über alle Verbindungen einer Adresse, sonst rät ein Skript mit immer neuen weiter.
    pub unknown_codes_per_address: RateLimit,
    pub max_rooms_per_address: usize,
    /// Bremst auch Räume, die gleich wieder verlassen werden und deshalb oben nicht zählen.
    pub new_rooms_per_address: RateLimit,
    /// `DAILY_SEND_LIMIT_MB`: So viel schickt der Server am Tag höchstens, danach ist bis Mitternacht (UTC) kein
    /// Online-Spiel mehr möglich. Render schenkt 5 GB im Monat, 150 MB am Tag bleiben darunter.
    pub daily_send_limit_mb: u32,
    /// In Bytes. Sonst verbraucht ein einziges Skript das Tageslimit für alle.
    pub sent_bytes_per_address: RateLimit,
    pub max_connections: usize,
    pub max_connections_per_address: usize,
    pub max_message_bytes: usize,
    /// Die App schickt alle 25 Sekunden ein Ping, still ist nur eine tote Verbindung.
    pub idle_timeout: Duration,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let list = |name, default: &str| -> Vec<String> {
            lookup(name)
                .unwrap_or_else(|| default.to_owned())
                .split(',')
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(str::to_owned)
                .collect()
        };
        let locked_games = list("LOCKED_GAMES", DEFAULT_LOCKED_GAMES)
            .into_iter()
            .map(|value| {
                value.replace('-', "_").parse().map_err(|_| ConfigError {
                    name: "LOCKED_GAMES",
                    value,
                })
            })
            .collect::<Result<_, _>>()?;
        let client_ip_header = lookup("CLIENT_IP_HEADER")
            .filter(|value| !value.trim().is_empty())
            .map(|value| {
                value.trim().parse::<HeaderName>().map_err(|_| ConfigError {
                    name: "CLIENT_IP_HEADER",
                    value,
                })
            })
            .transpose()?;
        Ok(Self {
            port: number(&lookup, "PORT", 8080)?,
            allowed_origins: list("ALLOWED_ORIGINS", DEFAULT_ALLOWED_ORIGINS),
            locked_games,
            street_view_daily_limit: number(&lookup, "STREET_VIEW_DAILY_LIMIT", 0)?,
            client_ip_header,
            max_messages_per_second: number(&lookup, "MAX_MESSAGES_PER_SECOND", 20)?,
            max_unknown_codes: 10,
            unknown_codes_per_address: RateLimit {
                limit: 30,
                refill: Duration::from_secs(10),
            },
            max_rooms_per_address: 10,
            new_rooms_per_address: RateLimit {
                limit: 20,
                refill: Duration::from_mins(1),
            },
            daily_send_limit_mb: number(&lookup, "DAILY_SEND_LIMIT_MB", 150)?,
            // 30 MB auf einmal, danach 5 KB pro Sekunde: Ein Tabu-Abend mit 8 Spielern braucht weniger
            sent_bytes_per_address: RateLimit {
                limit: 30_000_000,
                refill: Duration::from_micros(200),
            },
            max_connections: 2000,
            max_connections_per_address: 100,
            max_message_bytes: 8192,
            idle_timeout: Duration::from_mins(2),
        })
    }

    /// Ob eine Seite mit diesem `Origin` zugreifen darf.
    pub fn allows_origin(&self, origin: &str) -> bool {
        let origin = origin.trim_end_matches('/').to_ascii_lowercase();
        self.allowed_origins
            .iter()
            .any(|pattern| matches_pattern(&pattern.trim_end_matches('/').to_ascii_lowercase(), &origin))
    }
}

/// Eine leer angelegte Umgebungsvariable zählt wie eine fehlende.
fn number<T: std::str::FromStr>(
    lookup: impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: T,
) -> Result<T, ConfigError> {
    match lookup(name) {
        Some(value) if !value.trim().is_empty() => value.trim().parse().map_err(|_| ConfigError { name, value }),
        _ => Ok(default),
    }
}

/// `*` im Muster passt auf beliebig viele Zeichen, alles andere muss wörtlich stimmen.
fn matches_pattern(pattern: &str, value: &str) -> bool {
    let mut parts = pattern.split('*');
    let Some(mut rest) = value.strip_prefix(parts.next().unwrap_or_default()) else {
        return false;
    };
    let mut parts = parts.peekable();
    if parts.peek().is_none() {
        return rest.is_empty();
    }
    while let Some(part) = parts.next() {
        if parts.peek().is_none() {
            return rest.ends_with(part);
        }
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(values: &[(&str, &str)]) -> Result<Config, ConfigError> {
        Config::from_lookup(|name| {
            values
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn ohne_umgebung_gelten_die_vorgaben() {
        let config = config(&[]).expect("Vorgaben sind gültig");
        assert_eq!(config.port, 8080);
        assert_eq!(config.locked_games, HashSet::from([GameType::GeoBingo]));
        assert_eq!(config.street_view_daily_limit, 0);
        assert!(config.client_ip_header.is_none());
        assert!(config.allows_origin("http://localhost:5173"));
        assert!(!config.allows_origin("http://evil.example"));
    }

    #[test]
    fn leere_werte_schalten_frei_oder_nehmen_die_vorgabe() {
        let config = config(&[("LOCKED_GAMES", ""), ("STREET_VIEW_DAILY_LIMIT", "")]).expect("gültig");
        assert!(config.locked_games.is_empty());
        assert_eq!(config.street_view_daily_limit, 0);
    }

    #[test]
    fn unsinn_bricht_den_start_ab() {
        config(&[("PORT", "abc")]).unwrap_err();
        config(&[("STREET_VIEW_DAILY_LIMIT", "-1")]).unwrap_err();
        config(&[("LOCKED_GAMES", "SCHACH")]).unwrap_err();
    }

    #[test]
    fn origin_mit_platzhalter_und_schraegstrich() {
        let config =
            config(&[("ALLOWED_ORIGINS", "https://arynta.github.io/, https://*.example.com")]).expect("gültig");
        assert!(config.allows_origin("https://arynta.github.io"));
        assert!(config.allows_origin("https://a.example.com"));
        assert!(!config.allows_origin("https://example.com.evil.org"));
        assert!(!config.allows_origin("https://arynta.github.io.evil.org"));
    }
}
