//! Ein Spielraum: die Lobby (Spieler, Host, Spielauswahl, Bereit) und die Weitergabe der Spielaktionen
//! an das laufende [`Game`].

mod lobby;
mod play;
mod projection;
pub mod view;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;

use chrono::{DateTime, TimeDelta, Utc};
use uuid::Uuid;

use crate::clock::Clock;
use crate::error::{GameError, GameResult};
use crate::i18n::{Language, Text};

use super::player::{Player, PlayerId, Roster};
use super::{
    Game, GameType, GeoBingoOptions, ImpostorOptions, NobodyIsPerfectOptions, QuizDuelOptions, StreetViewBudget,
    TabuOptions, WavelengthOptions, cards, impostor_words, quiz_questions, roles, text,
};

pub const MAX_PLAYERS: usize = 20;
pub const DEFAULT_PLAYER_LIMIT: usize = 7;
/// Kleiner darf der Host das Limit nicht stellen, sonst passt kein Spiel mehr rein.
pub const MIN_PLAYER_LIMIT: usize = 3;
pub const MAX_NAME_LENGTH: usize = 20;
pub const MAX_WORD_LENGTH: usize = 30;
/// So lange darf die Verbindung fehlen. Danach verliert der Host die Leitung, und wer bei der Rückkehr in die
/// Lobby schon offline war, seinen Platz.
const MAX_ABSENCE: TimeDelta = TimeDelta::minutes(2);

/// Der Code, den man am Tisch vorliest.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RoomCode(String);

impl RoomCode {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for RoomCode {
    fn from(value: &str) -> Self {
        Self(value.to_owned())
    }
}

impl From<String> for RoomCode {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Display for RoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Mehr als jede eingebaute Liste Einträge hat.
const MAX_REMEMBERED: usize = 5000;

/// Merkt sich, was schon dran war, jedes nur einmal. Die Obergrenze hält ein Skript auf, das den Speicher mit
/// immer neuen eigenen Wörtern füllt.
fn remember(used: &mut Vec<String>, entries: impl IntoIterator<Item = String>) {
    for entry in entries {
        if !used.contains(&entry) {
            used.push(entry);
        }
    }
    let surplus = used.len().saturating_sub(MAX_REMEMBERED);
    used.drain(..surplus);
}

/// Was alle Räume eines Servers gemeinsam haben.
#[derive(Debug, Clone, Default)]
pub struct RoomSettings {
    /// Spiele, die man noch nicht wählen kann ("Bald verfügbar").
    pub locked_games: HashSet<GameType>,
    /// Gemeinsames Tageslimit aller Räume für Google Street View.
    pub street_view_budget: Arc<StreetViewBudget>,
}

#[derive(Debug)]
pub struct Room {
    code: RoomCode,
    clock: Arc<dyn Clock>,
    settings: RoomSettings,
    players: Roster,
    host_id: Option<PlayerId>,
    selected_game: GameType,
    player_limit: usize,
    impostor_options: ImpostorOptions,
    /// IDs der Kategorien, aus denen die Impostor-Wörter kommen. Reihenfolge wie in der Wortliste.
    impostor_categories: Vec<String>,
    /// Vom Host vorgegebenes Wort für die nächste Impostor-Runde.
    custom_word: Option<String>,
    /// Das Wort der Impostor zu `custom_word`, nur für Doppelgänger.
    custom_impostor_word: Option<String>,
    used_words: Vec<String>,
    /// Punkte aus allen beendeten Runden Impostor und Doppelgänger.
    impostor_scores: HashMap<PlayerId, u32>,
    /// Fehlt bei automatischer Anzahl passend zur Spielerzahl.
    werewolf_count: Option<usize>,
    werwolf_roles: Vec<String>,
    werwolf_host_is_game_master: bool,
    tabu_options: TabuOptions,
    /// Selbst gewählte Teams, nur wenn die Teams nicht automatisch sind.
    chosen_teams: HashMap<PlayerId, usize>,
    nobody_is_perfect_options: NobodyIsPerfectOptions,
    used_questions: Vec<String>,
    quiz_duel_options: QuizDuelOptions,
    /// IDs der Kategorien, aus denen die Quiz-Fragen kommen. Reihenfolge wie in der Fragendatei.
    quiz_categories: Vec<String>,
    /// IDs der Kategorien, aus denen die Tabu-Karten kommen. Reihenfolge wie in der Kartendatei.
    tabu_categories: Vec<String>,
    used_quiz_questions: Vec<quiz_questions::QuizQuestionId>,
    wavelength_options: WavelengthOptions,
    used_opposite_pairs: Vec<String>,
    buzzer_lockout: bool,
    geo_bingo_options: GeoBingoOptions,
    used_places: Vec<String>,
    /// Spieler, für die schon ein Google-Viewer gebucht ist. Die App behält ihren Viewer über alle Runden,
    /// deshalb zählt jeder Spieler pro Raum nur einmal.
    google_viewers: HashSet<PlayerId>,
    /// `None`, solange alle in der Lobby sind.
    game: Option<Game>,
    next_player_number: u32,
    last_activity: DateTime<Utc>,
}

impl Room {
    pub fn new(code: impl Into<RoomCode>, clock: Arc<dyn Clock>) -> Self {
        Self::with_settings(code, clock, RoomSettings::default())
    }

    pub fn with_settings(code: impl Into<RoomCode>, clock: Arc<dyn Clock>, settings: RoomSettings) -> Self {
        let last_activity = clock.now();
        Self {
            code: code.into(),
            clock,
            settings,
            players: Roster::new(),
            host_id: None,
            selected_game: GameType::Impostor,
            player_limit: DEFAULT_PLAYER_LIMIT,
            impostor_options: ImpostorOptions::default(),
            impostor_categories: impostor_words::preselected_category_ids(),
            custom_word: None,
            custom_impostor_word: None,
            used_words: Vec::new(),
            impostor_scores: HashMap::new(),
            werewolf_count: None,
            werwolf_roles: vec![roles::SEER.to_owned()],
            werwolf_host_is_game_master: false,
            tabu_options: TabuOptions::default(),
            chosen_teams: HashMap::new(),
            nobody_is_perfect_options: NobodyIsPerfectOptions::default(),
            used_questions: Vec::new(),
            quiz_duel_options: QuizDuelOptions::default(),
            quiz_categories: quiz_questions::category_ids(),
            tabu_categories: cards::preselected_category_ids(),
            used_quiz_questions: Vec::new(),
            wavelength_options: WavelengthOptions::default(),
            used_opposite_pairs: Vec::new(),
            buzzer_lockout: true,
            geo_bingo_options: GeoBingoOptions::default(),
            used_places: Vec::new(),
            google_viewers: HashSet::new(),
            game: None,
            next_player_number: 1,
            last_activity,
        }
    }

    pub fn code(&self) -> &RoomCode {
        &self.code
    }

    pub fn game(&self) -> Option<&Game> {
        self.game.as_ref()
    }

    pub fn selected_game(&self) -> GameType {
        self.selected_game
    }

    pub fn host_id(&self) -> Option<&PlayerId> {
        self.host_id.as_ref()
    }

    pub fn player_limit(&self) -> usize {
        self.player_limit
    }

    pub fn last_activity(&self) -> DateTime<Utc> {
        self.last_activity
    }

    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    /// Sitzt noch jemand mit offener Verbindung im Raum? Verlassene Räume bleiben bis zum Aufräumen stehen.
    pub fn has_connected_players(&self) -> bool {
        self.players.values().any(Player::connected)
    }

    /// In Beitrittsreihenfolge.
    pub fn players(&self) -> impl ExactSizeIterator<Item = &Player> {
        self.players.values()
    }

    /// Läuft schon ein Spiel, wartet der Neue bis zur nächsten Runde. Nur beim Buzzer ist er gleich dabei.
    pub fn add_player(&mut self, raw_name: &str) -> GameResult<&Player> {
        if self.players.len() >= self.player_limit {
            return Err(GameError::new("error.room.full"));
        }
        let name = text::clean_name(raw_name)?;
        if self.players.values().any(|p| text::looks_same(p.name(), &name)) {
            return Err(Text::new("error.name.taken").arg(name.as_str()).into());
        }

        let id = PlayerId::from(format!("p{}", self.next_player_number));
        self.next_player_number += 1;
        let player = Player::new(id.clone(), Uuid::new_v4().to_string(), name);
        if self.host_id.is_none() {
            self.host_id = Some(id.clone());
        }
        match &mut self.game {
            Some(Game::Buzzer(game)) => game.join(id.clone()),
            Some(Game::Tabu(_)) if !self.tabu_options.auto_teams() => self.join_smallest_team(&id),
            _ => {}
        }
        self.players.insert(id.clone(), player);
        self.replace_gone_host();
        self.touch();
        self.require(&id)
    }

    pub fn find_by_secret(&self, secret: &str) -> Option<&Player> {
        self.players.values().find(|p| p.secret() == secret)
    }

    /// Teams wählt man nur in der Lobby. Ohne Team würde der Neue die nächste Runde blockieren.
    fn join_smallest_team(&mut self, player: &PlayerId) {
        let teams = self.chosen_team_ids();
        if let Some((team, _)) = teams.iter().enumerate().min_by_key(|(_, members)| members.len()) {
            self.chosen_teams.insert(player.clone(), team);
        }
    }

    /// Später dazugekommen und im laufenden Spiel noch nicht dabei. Die Spielleitung wartet nie.
    pub fn is_waiting(&self, player: &PlayerId) -> bool {
        let is_host = self.host_id.as_ref() == Some(player);
        !is_host && self.game.as_ref().is_some_and(|game| !game.takes_part(player))
    }

    /// Spieler verlässt den Raum. Im laufenden Spiel bleibt er drin und gilt nur als offline, außer er wartet noch.
    pub fn leave(&mut self, player: &PlayerId) -> GameResult {
        self.require(player)?;
        if self.game.is_some() && !self.is_waiting(player) {
            self.set_connected(player, false);
            self.require_mut(player)?.offline_since = None;
            self.replace_gone_host();
            return Ok(());
        }
        self.remove_player(player);
        self.replace_gone_host();
        self.touch();
        Ok(())
    }

    pub fn set_connected(&mut self, player: &PlayerId, connected: bool) {
        let now = self.clock.now();
        let Some(entry) = self.players.get_mut(player) else {
            return;
        };
        entry.connected = connected;
        entry.offline_since = (!connected).then_some(now);
        entry.seat_held_until = None;
        // Wer offline geht, soll eine laufende Abstimmung nicht blockieren
        match &mut self.game {
            Some(Game::Impostor(game)) => game.close_voting_if_complete(&self.players),
            Some(Game::NobodyIsPerfect(game)) => game.close_stage_if_complete(&self.players),
            Some(Game::QuizDuel(game)) => game.close_stage_if_complete(&self.players),
            Some(Game::Wavelength(game)) => game.close_stage_if_complete(&self.players),
            Some(Game::GeoBingo(game)) => game.resolve_complete_claims(&self.players),
            _ => {}
        }
        self.replace_gone_host();
        self.touch();
    }

    pub fn set_language(&mut self, player: &PlayerId, language: Language) -> GameResult {
        self.require_mut(player)?.language = language;
        Ok(())
    }

    pub fn set_ready(&mut self, player: &PlayerId, ready: bool) -> GameResult {
        let between_rounds = self.game.as_ref().is_none_or(Game::between_rounds);
        let entry = self.require_mut(player)?;
        if !between_rounds {
            return Err(GameError::new("error.room.roundRunning"));
        }
        entry.ready = ready;
        self.touch();
        Ok(())
    }

    fn remove_player(&mut self, player: &PlayerId) {
        self.players.shift_remove(player);
        self.chosen_teams.remove(player);
        self.impostor_scores.remove(player);
    }

    /// Ist der Host weg, übernimmt der Erste in Beitrittsreihenfolge, der online ist. Ist niemand online, wartet
    /// der Wechsel, bis jemand kommt. `true`, wenn der Host gewechselt hat.
    fn replace_gone_host(&mut self) -> bool {
        let now = self.clock.now();
        let host = self.host_id.as_ref().and_then(|host| self.players.get(host));
        if host.is_some_and(|host| !host.is_gone(now, MAX_ABSENCE)) {
            return false;
        }
        let Some(successor) = self.players.values().find(|p| p.connected).map(|p| p.id().clone()) else {
            return false;
        };
        // Als Host würde ein Wartender nicht mehr warten und sähe das geheime Wort
        let round_cannot_go_on = self.is_waiting(&successor) || self.game.as_ref().is_some_and(Game::has_game_master);
        self.host_id = Some(successor);
        if round_cannot_go_on {
            self.custom_word = None;
            self.custom_impostor_word = None;
            self.return_to_lobby();
        }
        true
    }

    fn require(&self, player: &PlayerId) -> GameResult<&Player> {
        self.players
            .get(player)
            .ok_or_else(|| GameError::new("error.room.notInRoom"))
    }

    fn require_mut(&mut self, player: &PlayerId) -> GameResult<&mut Player> {
        self.players
            .get_mut(player)
            .ok_or_else(|| GameError::new("error.room.notInRoom"))
    }

    fn require_host(&self, requester: &PlayerId) -> GameResult {
        if self.host_id.as_ref() != Some(requester) {
            return Err(GameError::new("error.room.hostOnly"));
        }
        Ok(())
    }

    fn require_lobby(&self) -> GameResult {
        if self.game.is_some() {
            return Err(GameError::new("error.room.lobbyOnly"));
        }
        Ok(())
    }

    fn reset_ready(&mut self) {
        for player in self.players.values_mut() {
            player.ready = false;
        }
    }

    fn touch(&mut self) {
        self.last_activity = self.clock.now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemerktes_steht_einmal_drin_und_waechst_nicht_endlos() {
        let mut used = Vec::new();
        remember(&mut used, ["Hund".to_owned(), "Hund".to_owned()]);
        assert_eq!(used, ["Hund"]);
        remember(&mut used, (0..MAX_REMEMBERED).map(|i| i.to_string()));
        assert_eq!(used.len(), MAX_REMEMBERED);
        assert!(!used.contains(&"Hund".to_owned()), "das Älteste fällt weg");
    }
}
