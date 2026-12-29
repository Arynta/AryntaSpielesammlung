use std::fmt;

use chrono::{DateTime, TimeDelta, Utc};
use indexmap::IndexMap;
use serde::Serialize;

use crate::i18n::Language;

/// Öffentliche Kennung eines Spielers, wird allen Mitspielern geschickt.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct PlayerId(String);

impl PlayerId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for PlayerId {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for PlayerId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Display for PlayerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Alle Spieler eines Raums in Beitrittsreihenfolge.
pub type Roster = IndexMap<PlayerId, Player>;

#[derive(Clone)]
pub struct Player {
    id: PlayerId,
    secret: String,
    name: String,
    pub(super) alive: bool,
    pub(super) connected: bool,
    /// Seit wann die Verbindung fehlt. `None` auch bei Spielern, die absichtlich gegangen sind.
    pub(super) offline_since: Option<DateTime<Utc>>,
    /// So lange bleibt der Platz nach der Rückkehr in die Lobby frei, falls er da keine Verbindung hatte.
    pub(super) seat_held_until: Option<DateTime<Utc>>,
    pub(super) ready: bool,
    pub(super) language: Language,
}

impl Player {
    pub(super) fn new(id: PlayerId, secret: String, name: String) -> Self {
        Self {
            id,
            secret,
            name,
            alive: true,
            connected: true,
            offline_since: None,
            seat_held_until: None,
            ready: false,
            language: Language::De,
        }
    }

    pub fn id(&self) -> &PlayerId {
        &self.id
    }

    /// Kennt nur das Handy des Spielers selbst. Damit meldet es sich nach einem Neuladen wieder an.
    pub fn secret(&self) -> &str {
        &self.secret
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn alive(&self) -> bool {
        self.alive
    }

    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Verlassen hat er den Raum, oder die Verbindung fehlt schon zu lange.
    pub(super) fn is_gone(&self, now: DateTime<Utc>, max_absence: TimeDelta) -> bool {
        !self.connected && self.offline_since.is_none_or(|since| since + max_absence <= now)
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    /// Sprache seines Handys: für seine Ansicht und, wenn er Host ist, für die Spielinhalte.
    pub fn language(&self) -> Language {
        self.language
    }
}

/// Ohne Name und Geheimnis, damit beides nie in einem Log landet.
impl fmt::Debug for Player {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Player")
            .field("id", &self.id)
            .field("connected", &self.connected)
            .field("ready", &self.ready)
            .finish_non_exhaustive()
    }
}

pub(super) fn name_of(roster: &Roster, id: &PlayerId) -> String {
    roster.get(id).map(|player| player.name.clone()).unwrap_or_default()
}

pub(super) fn is_connected(roster: &Roster, id: &PlayerId) -> bool {
    roster.get(id).is_some_and(Player::connected)
}
