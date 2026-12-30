//! Räume und Spiele, ohne Netzwerk. Nichts hier ist threadsicher, das übernimmt der Server.

mod buzzer;
mod data;
mod geo_bingo;
mod impostor;
mod nobody_is_perfect;
mod player;
mod punktlandung;
mod quiz_duel;
mod registry;
mod room;
mod street_view;
mod tabu;
mod text;
mod werwolf;

use std::str::FromStr;

use chrono::{DateTime, Utc};
use serde::Serialize;

use crate::error::GameError;
use crate::i18n::Text;

pub use buzzer::BuzzerGame;
pub use geo_bingo::{Decision, GeoBingoGame, GeoBingoOptions, Spot, VOTE_TIME};
pub use impostor::{ImpostorGame, ImpostorOptions, ImpostorWordDistance, Part, SecretWord, impostor_words};
pub use nobody_is_perfect::{Choice, NobodyIsPerfectGame, NobodyIsPerfectOptions, Question, questions};
pub use player::{Player, PlayerId, Roster};
pub use punktlandung::{OppositePair, PunktlandungGame, PunktlandungOptions, opposite_pairs};
pub use quiz_duel::{QuizDuelGame, QuizDuelOptions, QuizQuestion, quiz_questions};
pub use registry::{MAX_ROOMS, RoomRegistry};
pub use room::view::*;
pub use room::{
    DEFAULT_PLAYER_LIMIT, MAX_NAME_LENGTH, MAX_PLAYERS, MAX_WORD_LENGTH, MIN_PLAYER_LIMIT, Room, RoomCode, RoomSettings,
};
pub use street_view::{StreetViewBudget, StreetViewSource};
pub use tabu::{CardResult, Outcome, TabuCard, TabuGame, TabuOptions, cards};
pub use werwolf::{Role, WerwolfGame, role_distribution, roles};

/// Die Spiele, die der Host in der Lobby auswählen kann.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GameType {
    Werwolf,
    Impostor,
    Doppelgaenger,
    Tabu,
    NobodyIsPerfect,
    QuizDuel,
    Punktlandung,
    Buzzer,
    GeoBingo,
}

impl GameType {
    /// In der Reihenfolge, in der die Lobby sie zeigt.
    pub const ALL: [Self; 9] = [
        Self::Werwolf,
        Self::Impostor,
        Self::Doppelgaenger,
        Self::Tabu,
        Self::NobodyIsPerfect,
        Self::QuizDuel,
        Self::Punktlandung,
        Self::Buzzer,
        Self::GeoBingo,
    ];

    /// Name auf der Leitung und in den Sprachdateien.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Werwolf => "WERWOLF",
            Self::Impostor => "IMPOSTOR",
            Self::Doppelgaenger => "DOPPELGAENGER",
            Self::Tabu => "TABU",
            Self::NobodyIsPerfect => "NOBODY_IS_PERFECT",
            Self::QuizDuel => "QUIZ_DUEL",
            Self::Punktlandung => "PUNKTLANDUNG",
            Self::Buzzer => "BUZZER",
            Self::GeoBingo => "GEO_BINGO",
        }
    }

    pub const fn min_players(self) -> usize {
        match self {
            Self::Werwolf | Self::Tabu => 4,
            Self::Impostor | Self::Doppelgaenger | Self::NobodyIsPerfect | Self::Punktlandung => 3,
            Self::QuizDuel | Self::Buzzer | Self::GeoBingo => 2,
        }
    }

    pub fn display_name(self) -> Text {
        Text::new(format!("game.{}.name", self.id()))
    }

    pub fn description(self) -> Text {
        Text::new(format!("game.{}.description", self.id()))
    }
}

impl FromStr for GameType {
    type Err = GameError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let wanted = raw.trim().to_uppercase();
        Self::ALL
            .into_iter()
            .find(|game| game.id() == wanted)
            .ok_or_else(|| GameError::new("error.unknownGame"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Phase {
    /// Spieler treten bei, wählen das Spiel und machen sich bereit.
    Lobby,

    // Werwolf
    Night,
    Day,

    // Impostor
    /// Jeder sieht sein Wort, Hinweise und Diskussion laufen am Tisch.
    Word,
    Voting,
    /// Ergebnis einer Runde bzw. Spielende.
    Result,

    // Tabu
    /// Das nächste Team ist dran, der Erklärer startet die Uhr.
    TurnReady,
    /// Die Uhr läuft.
    Turn,

    // Nobody is Perfect
    /// Jeder denkt sich eine Antwort aus. Punktlandung: Einer schreibt einen Hinweis.
    Writing,
    /// Alle Antworten stehen zur Wahl, jeder tippt auf die echte. Punktlandung: Alle anderen stellen den Zeiger.
    Guessing,
    /// Auflösung einer Frage. Nach der letzten Frage kommt stattdessen `Result`.
    Reveal,

    // Buzzer
    /// Die Spieler drücken, die Spielleitung gibt wieder frei.
    Buzzer,

    // Geo-Bingo
    /// Alle suchen Motive und stimmen über Funde ab. Danach kommt `Result`.
    GeoBingo,
}

/// Ein laufendes Spiel in einem Raum. Die Lobby (Spieler, Host, Bereit) verwaltet [`Room`].
#[derive(Debug)]
pub enum Game {
    Werwolf(WerwolfGame),
    Impostor(ImpostorGame),
    Tabu(Box<TabuGame>),
    NobodyIsPerfect(Box<NobodyIsPerfectGame>),
    QuizDuel(Box<QuizDuelGame>),
    Punktlandung(Box<PunktlandungGame>),
    Buzzer(BuzzerGame),
    GeoBingo(GeoBingoGame),
}

impl Game {
    pub fn phase(&self) -> Phase {
        match self {
            Self::Werwolf(game) => game.phase(),
            Self::Impostor(game) => game.phase(),
            Self::Tabu(game) => game.phase(),
            Self::NobodyIsPerfect(game) => game.phase(),
            Self::QuizDuel(game) => game.phase(),
            Self::Punktlandung(game) => game.phase(),
            Self::Buzzer(_) => Phase::Buzzer,
            Self::GeoBingo(game) => game.phase(),
        }
    }

    pub fn round(&self) -> u32 {
        match self {
            Self::Werwolf(game) => game.round(),
            Self::Impostor(game) => game.round(),
            Self::Tabu(game) => game.round(),
            Self::NobodyIsPerfect(game) => game.round(),
            Self::QuizDuel(game) => game.round(),
            Self::Punktlandung(game) => game.round(),
            Self::Buzzer(game) => game.round(),
            Self::GeoBingo(game) => game.round(),
        }
    }

    /// Ob dieser Spieler im laufenden Spiel dabei ist, auch als Spielleitung mit eigener Aufgabe. Wer später
    /// dazugekommen ist, wartet und darf nichts vom Spiel sehen.
    pub fn takes_part(&self, player: &PlayerId) -> bool {
        match self {
            Self::Werwolf(game) => game.takes_part(player),
            Self::Impostor(game) => game.takes_part(player),
            Self::Tabu(game) => game.takes_part(player),
            Self::NobodyIsPerfect(game) => game.takes_part(player),
            Self::QuizDuel(game) => game.takes_part(player),
            Self::Punktlandung(game) => game.takes_part(player),
            Self::Buzzer(game) => game.takes_part(player),
            Self::GeoBingo(game) => game.takes_part(player),
        }
    }

    /// Ob die Spielleitung nur leitet. Dann kann kein Mitspieler für sie einspringen: Er sähe alle Rollen oder
    /// das Wort oder würde sich beim Buzzer selbst werten.
    pub(super) fn has_game_master(&self) -> bool {
        match self {
            Self::Werwolf(game) => game.has_game_master(),
            Self::Impostor(game) => game.has_game_master(),
            Self::Buzzer(_) => true,
            Self::Tabu(_)
            | Self::NobodyIsPerfect(_)
            | Self::QuizDuel(_)
            | Self::Punktlandung(_)
            | Self::GeoBingo(_) => false,
        }
    }

    /// Ob die Spieler sich gerade für die nächste Runde bereit machen können.
    pub fn between_rounds(&self) -> bool {
        match self {
            Self::Werwolf(_) | Self::Buzzer(_) => false,
            Self::Impostor(_)
            | Self::Tabu(_)
            | Self::NobodyIsPerfect(_)
            | Self::QuizDuel(_)
            | Self::Punktlandung(_)
            | Self::GeoBingo(_) => self.phase() == Phase::Result,
        }
    }
}

/// Restzeit in Millisekunden, nie negativ. So zählt jedes Handy unabhängig von seiner Uhr richtig herunter.
fn remaining_ms(deadline: DateTime<Utc>, now: DateTime<Utc>) -> i64 {
    (deadline - now).num_milliseconds().max(0)
}
