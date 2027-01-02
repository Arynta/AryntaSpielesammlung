//! Das Protokoll zwischen Handy und Server. Die App spiegelt es in `app/lib/domain/models/messages.dart`.

use serde::{Deserialize, Serialize};

use crate::game::{ImpostorWordDistance, Phase, RoomView};

/// Felder, die jede Nachricht tragen kann.
#[derive(Debug, Deserialize)]
pub(super) struct Envelope {
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// `de` oder `en`, auch ohne Raum.
    pub language: Option<String>,
}

/// Nachricht vom Handy an den Server. Fehlende Angaben beantwortet der Server mit einem eigenen Text,
/// deshalb sind sie hier optional.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(super) enum Command {
    Ping,
    Create {
        name: Option<String>,
    },
    Join {
        code: Option<String>,
        name: Option<String>,
    },
    /// Nach dem Neuladen der Seite.
    Rejoin {
        code: Option<String>,
        secret: Option<String>,
    },
    Leave,
    SetLanguage,
    SelectGame {
        game: Option<String>,
    },
    SetReady {
        ready: Option<bool>,
    },
    ConfigureImpostor {
        impostor_sees_category: Option<bool>,
        /// Leer = Wortliste.
        custom_word: Option<String>,
        /// Nur Doppelgänger: das Wort der Impostor zu `custom_word`.
        custom_impostor_word: Option<String>,
    },
    SetImpostorCategories {
        categories: Option<Vec<String>>,
    },
    SetImpostorOptions {
        impostor_count: Option<i32>,
        random_start_player: Option<bool>,
        /// Fehlt = sie sehen sich.
        impostors_see_each_other: Option<bool>,
        /// Fehlt = das Gegenstück aus dem Wortpaar.
        impostor_word_distance: Option<ImpostorWordDistance>,
    },
    ConfigureWerwolf {
        /// Fehlt = automatisch.
        werewolf_count: Option<i32>,
        roles: Option<Vec<String>>,
        host_is_game_master: Option<bool>,
    },
    ConfigureTabu {
        turn_seconds: Option<i32>,
        auto_teams: Option<bool>,
        team_count: Option<i32>,
        target_score: Option<i32>,
    },
    ChooseTeam {
        team: Option<i32>,
        /// Nur der Host, um andere zu verschieben.
        target_id: Option<String>,
    },
    StartTurn,
    /// `word` ist die Karte, die das Handy beim Tippen gezeigt hat. Fehlt bei älteren Apps.
    WordCorrect {
        word: Option<String>,
    },
    WordSkip {
        word: Option<String>,
    },
    Buzz {
        word: Option<String>,
    },
    CancelTurn,
    ConfigureNobodyIsPerfect {
        question_count: Option<i32>,
    },
    SubmitAnswer {
        answer: Option<String>,
    },
    GuessAnswer {
        /// Buchstabe der Antwort.
        choice: Option<String>,
    },
    ConfigureWavelength {
        clues_per_player: Option<i32>,
    },
    SubmitClue {
        clue: Option<String>,
    },
    TipPosition {
        /// Stelle auf der Skala, 0 ist ganz links und 100 ganz rechts.
        position: Option<i32>,
    },
    SkipWaiting {
        phase: Option<Phase>,
        round: Option<u32>,
    },
    NextQuestion {
        phase: Option<Phase>,
        round: Option<u32>,
    },
    ConfigureQuizDuel {
        question_count: Option<i32>,
    },
    SetQuizDuelCategories {
        categories: Option<Vec<String>>,
    },
    SetTabuCategories {
        categories: Option<Vec<String>>,
    },
    ConfigureBuzzer {
        lockout: Option<bool>,
    },
    PressBuzzer,
    ReleaseBuzzer,
    /// Gilt nur, solange `target_id` der Erste in der Reihenfolge ist.
    JudgeBuzzer {
        target_id: Option<String>,
        correct: Option<bool>,
    },
    ConfigureGeoBingo {
        minutes: Option<i32>,
        /// Felder pro Reihe.
        size: Option<i32>,
    },
    SetGeoBingoMotifs {
        /// Leere Liste = nur Standardliste.
        motifs: Option<Vec<String>>,
    },
    /// Die gemeldete Ansicht.
    ClaimGeoBingoField {
        field: Option<i32>,
        image_id: Option<String>,
        x: Option<f64>,
        y: Option<f64>,
        zoom: Option<f64>,
    },
    VoteGeoBingo {
        claim_id: Option<String>,
        accept: Option<bool>,
    },
    SetPlayerLimit {
        player_limit: Option<i32>,
    },
    Kick {
        target_id: Option<String>,
    },
    Start,
    /// `phase` und `round` sind das, was das Handy beim Tippen gezeigt hat. Fehlen bei älteren Apps.
    NextPhase {
        phase: Option<Phase>,
        round: Option<u32>,
    },
    /// Werwolf: jemanden als tot abhaken oder zurückholen.
    SetAlive {
        target_id: Option<String>,
        alive: Option<bool>,
    },
    StartVoting,
    Vote {
        target_id: Option<String>,
    },
    NextRound,
    BackToLobby,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum ServerMessage<'a> {
    Pong,
    Joined {
        code: &'a str,
        secret: &'a str,
    },
    State {
        state: Box<RoomView>,
    },
    Left,
    Kicked,
    /// Der Spieler hat sich mit einer neuen Verbindung gemeldet, diese hier gehört zu keinem Platz mehr.
    Replaced,
    Error {
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        key: Option<&'a str>,
    },
}
