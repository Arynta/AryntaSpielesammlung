//! Das, was ein bestimmter Spieler vom Raum sehen darf. Jeder bekommt seine eigene Ansicht, damit Rollen
//! und Wörter geheim bleiben. Die Feldnamen sind das Protokoll zur App.

use serde::Serialize;

use crate::game::{
    CardResult, Decision, GameType, ImpostorWordDistance, Part, Phase, PlayerId, Role, StreetViewSource, TabuCard,
    roles,
};
use crate::i18n::Language;

/// Kategorien, Rollen und Beschreibungen sind nur in der Lobby und nur beim gewählten Spiel gefüllt.
///
/// `werwolf`, `impostor`, `tabu`, `nobody_is_perfect`, `quiz_duel`, `punktlandung`, `buzzer` bzw. `geo_bingo`
/// ist nur gefüllt, solange das jeweilige Spiel läuft.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomView {
    pub code: String,
    pub game: GameType,
    pub games: Vec<GameOption>,
    pub impostor_settings: ImpostorSettings,
    pub werwolf_settings: WerwolfSettings,
    pub tabu_settings: TabuSettings,
    pub nobody_is_perfect_settings: NobodyIsPerfectSettings,
    pub quiz_duel_settings: QuizDuelSettings,
    pub punktlandung_settings: PunktlandungSettings,
    pub buzzer_settings: BuzzerSettings,
    pub geo_bingo_settings: GeoBingoSettings,
    pub player_limit: PlayerLimit,
    pub phase: Phase,
    pub round: u32,
    pub host_id: Option<PlayerId>,
    pub players: Vec<PlayerView>,
    pub can_start: bool,
    pub start_hint: Option<String>,
    pub you: You,
    pub werwolf: Option<WerwolfView>,
    pub impostor: Option<ImpostorView>,
    pub tabu: Option<TabuView>,
    pub nobody_is_perfect: Option<NobodyIsPerfectView>,
    pub quiz_duel: Option<QuizDuelView>,
    pub punktlandung: Option<PunktlandungView>,
    pub buzzer: Option<BuzzerView>,
    pub geo_bingo: Option<GeoBingoView>,
}

/// Öffentliche Infos über einen Mitspieler (ohne Rolle!).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "jeder Hinweis neben dem Namen ist ein Feld des Protokolls"
)]
pub struct PlayerView {
    pub id: PlayerId,
    pub name: String,
    pub alive: bool,
    pub connected: bool,
    pub ready: bool,
    /// Kam mitten im Spiel dazu und spielt erst ab der nächsten Runde mit.
    pub waiting: bool,
}

/// Infos nur für den Spieler selbst.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct You {
    pub id: PlayerId,
    pub name: String,
    pub host: bool,
    pub ready: bool,
}

/// Ein Spiel, das der Host auswählen kann. `locked`: noch nicht wählbar ("Bald verfügbar").
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameOption {
    #[serde(rename = "type")]
    pub game: GameType,
    pub name: String,
    pub description: String,
    pub min_players: usize,
    pub locked: bool,
}

/// `custom_word` steht nur in der Ansicht des Hosts, alle anderen sehen nur, ob eins gesetzt ist.
/// Kategorien werden über ihre ID gewählt, `category_names` sind die Namen in derselben Reihenfolge.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "jedes Häkchen der Lobby ist ein Feld des Protokolls"
)]
pub struct ImpostorSettings {
    pub impostor_sees_category: bool,
    pub custom_word_set: bool,
    pub custom_word: Option<String>,
    pub custom_impostor_word: Option<String>,
    pub all_categories: Vec<String>,
    pub category_names: Vec<String>,
    pub selected_categories: Vec<String>,
    pub impostor_count: usize,
    pub max_impostor_count: usize,
    pub random_start_player: bool,
    pub impostors_see_each_other: bool,
    pub impostor_word_distance: ImpostorWordDistance,
}

/// `werewolf_count` fehlt bei automatischer Anzahl. `effective_werewolf_count` sagt, wie viele es mit
/// den Spielern im Raum gerade wären.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WerwolfSettings {
    pub werewolf_count: Option<usize>,
    pub effective_werewolf_count: usize,
    pub all_roles: Vec<RoleCard>,
    pub selected_roles: Vec<String>,
    pub host_is_game_master: bool,
}

/// `teams`: Spieler-IDs pro Team, wenn jeder sein Team selbst wählt.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabuSettings {
    /// IDs der Kategorien. `category_names` sind die Namen dazu in derselben Reihenfolge.
    pub all_categories: Vec<String>,
    pub category_names: Vec<String>,
    pub selected_categories: Vec<String>,
    pub turn_seconds: u32,
    pub auto_teams: bool,
    pub team_count: usize,
    pub target_score: u32,
    pub teams: Vec<Vec<PlayerId>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabuTeam {
    pub name: String,
    pub player_ids: Vec<PlayerId>,
    pub score: u32,
}

/// `card` sehen nur Erklärer und Aufpasser.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TabuView {
    pub teams: Vec<TabuTeam>,
    pub current_team: usize,
    pub watcher_team: usize,
    pub explainer_id: PlayerId,
    pub watcher_id: PlayerId,
    pub your_team: Option<usize>,
    pub remaining_ms: i64,
    pub turn_seconds: u32,
    pub target_score: u32,
    pub card: Option<TabuCard>,
    pub turn_results: Vec<CardResult>,
    pub last_turn: Vec<CardResult>,
    pub winner_team: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NobodyIsPerfectSettings {
    pub question_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NobodyIsPerfectChoice {
    pub id: String,
    pub text: String,
}

/// Eine Antwort nach der Auflösung: wer sie erfunden hat (fehlt bei der echten) und wer darauf getippt hat.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NobodyIsPerfectReveal {
    pub id: String,
    pub text: String,
    pub correct: bool,
    pub author_id: Option<PlayerId>,
    pub guesser_ids: Vec<PlayerId>,
}

/// `gained`: Punkte für die zuletzt aufgelöste Frage.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NobodyIsPerfectScore {
    pub player_id: PlayerId,
    pub score: u32,
    pub gained: u32,
}

/// `choices` gibt es ab dem Tippen, die echte `answer` und `reveal` erst nach der Auflösung. Wer welche
/// Antwort erfunden hat, steht vorher nirgends drin, nur die eigene (`your_choice_id`).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NobodyIsPerfectView {
    pub question_number: u32,
    pub question_count: usize,
    pub question: String,
    pub answer: Option<String>,
    pub participant_ids: Vec<PlayerId>,
    pub answered_ids: Vec<PlayerId>,
    pub your_answer: Option<String>,
    pub choices: Vec<NobodyIsPerfectChoice>,
    pub your_choice_id: Option<String>,
    pub guessed_ids: Vec<PlayerId>,
    pub your_guess: Option<String>,
    pub reveal: Vec<NobodyIsPerfectReveal>,
    pub scores: Vec<NobodyIsPerfectScore>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PunktlandungSettings {
    pub clues_per_player: usize,
}

/// Wohin ein Spieler seinen Zeiger gestellt hat.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PunktlandungTip {
    pub player_id: PlayerId,
    pub position: u32,
}

/// `gained`: Punkte aus der zuletzt aufgelösten Runde.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PunktlandungScore {
    pub player_id: PlayerId,
    pub score: u32,
    pub gained: u32,
}

/// Stellen auf der Skala gehen von 0 (ganz links) bis 100 (ganz rechts). `target` bekommt vor der Auflösung
/// nur, wer den Hinweis gibt. Die fremden `tips` gibt es erst danach, vorher nur, wer schon getippt hat.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PunktlandungView {
    pub round_number: u32,
    pub round_count: usize,
    pub left: String,
    pub right: String,
    pub clue_giver_id: PlayerId,
    pub clue: Option<String>,
    pub target: Option<u32>,
    pub participant_ids: Vec<PlayerId>,
    pub tipped_ids: Vec<PlayerId>,
    pub your_tip: Option<u32>,
    pub tips: Vec<PunktlandungTip>,
    pub scores: Vec<PunktlandungScore>,
}

/// Kategorien wie bei [`ImpostorSettings`].
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuizDuelSettings {
    pub question_count: usize,
    pub all_categories: Vec<String>,
    pub category_names: Vec<String>,
    pub selected_categories: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuizDuelChoice {
    pub id: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuizDuelGuess {
    pub player_id: PlayerId,
    pub choice_id: String,
}

/// `gained`: Punkte für die gerade aufgelöste Frage.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuizDuelScore {
    pub player_id: PlayerId,
    pub score: u32,
    pub gained: u32,
}

/// `correct_id`, `explanation` und `guesses` gibt es erst nach der Auflösung, vorher nur, wer schon
/// getippt hat.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuizDuelView {
    pub question_number: u32,
    pub question_count: usize,
    pub question: String,
    pub choices: Vec<QuizDuelChoice>,
    pub correct_id: Option<String>,
    pub explanation: Option<String>,
    pub participant_ids: Vec<PlayerId>,
    pub guessed_ids: Vec<PlayerId>,
    pub your_guess: Option<String>,
    pub guesses: Vec<QuizDuelGuess>,
    pub scores: Vec<QuizDuelScore>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuzzerSettings {
    pub lockout: bool,
}

/// `offset_ms`: wie viel später als der Erste gedrückt wurde.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuzzerPress {
    pub player_id: PlayerId,
    pub rank: usize,
    pub offset_ms: i64,
}

/// Die ganze Reihenfolge (`presses`) sieht nur die Spielleitung, Spieler nur ihren Platz. `wrong_ids`: wer bei
/// dieser Frage schon falsch lag.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuzzerView {
    pub lockout: bool,
    pub presses: Vec<BuzzerPress>,
    pub your_rank: Option<usize>,
    pub can_press: bool,
    pub wrong_ids: Vec<PlayerId>,
    pub scores: Vec<BuzzerScore>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuzzerScore {
    pub player_id: PlayerId,
    pub score: u32,
}

/// `size`: Felder pro Reihe. `motifs`: eigene Begriffe des Hosts.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeoBingoSettings {
    pub minutes: u32,
    pub min_minutes: u32,
    pub max_minutes: u32,
    pub size: usize,
    pub min_size: usize,
    pub max_size: usize,
    pub motifs: Vec<String>,
    pub max_motifs: usize,
    pub max_motif_length: usize,
}

/// `fields`: bestätigte Felder der Karte, zeilenweise nummeriert.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeoBingoScore {
    pub player_id: PlayerId,
    pub fields: Vec<usize>,
}

/// Ein Fund, über den gerade abgestimmt wird. `image_id`, `x`, `y` und `zoom` zeigen genau die gemeldete
/// Ansicht. `your_vote` fehlt, solange man nicht abgestimmt hat.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeoBingoClaim {
    pub id: String,
    pub player_id: PlayerId,
    pub field: usize,
    pub image_id: String,
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    pub remaining_ms: i64,
    pub voted_ids: Vec<PlayerId>,
    pub your_vote: Option<bool>,
}

/// `lat`/`lng`: Mittelpunkt, um den die App das Startbild sucht. `winner_ids` ist erst am Ende gefüllt,
/// `winning_line` nur, wenn jemand eine Reihe voll hat.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeoBingoView {
    pub place: String,
    pub lat: f64,
    pub lng: f64,
    pub source: StreetViewSource,
    pub board: Vec<String>,
    pub remaining_ms: i64,
    pub scores: Vec<GeoBingoScore>,
    pub claims: Vec<GeoBingoClaim>,
    pub decisions: Vec<Decision>,
    pub winner_ids: Vec<PlayerId>,
    pub winning_line: Option<Vec<usize>>,
}

/// Aktuelles Limit und in welchem Bereich der Host es gerade einstellen darf.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerLimit {
    pub value: usize,
    pub min: usize,
    pub max: usize,
}

/// Eine Rolle so, wie sie auf der Karte steht.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleCard {
    pub id: String,
    pub name: String,
    pub team: String,
    pub team_name: String,
    pub description: String,
}

impl RoleCard {
    pub(in crate::game) fn new(role: &Role, language: Language) -> Self {
        let translated = roles::by_id(&role.id, language).unwrap_or(role);
        Self {
            id: role.id.clone(),
            name: translated.name.clone(),
            team: role.team.clone(),
            team_name: roles::team_name(&role.team, language),
            description: translated.description.clone(),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleAssignment {
    pub player_id: PlayerId,
    pub player_name: String,
    pub role: RoleCard,
}

/// Für Mitspieler: eigene Karte, bekannte Wölfe und beim Dieb die übrigen Karten. Für die Spielleitung:
/// `game_master`, alle Rollen in `overview` und die übrigen Karten.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WerwolfView {
    pub game_master: bool,
    pub role: Option<RoleCard>,
    pub known_wolves: Vec<String>,
    pub leftover_roles: Vec<String>,
    pub overview: Option<Vec<RoleAssignment>>,
    /// Nur nachts und nur für die Spielleitung, in der Reihenfolge des Aufrufs.
    pub night_calls: Vec<NightCall>,
}

/// `player_names`: wer davon noch lebt. Leer und nicht `dead` heißt, die Karte liegt beim Dieb in der Mitte.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NightCall {
    pub role_id: String,
    pub name: String,
    pub task: String,
    pub player_names: Vec<String>,
    pub dead: bool,
}

/// `word` fehlt bei Impostorn, bei Doppelgänger ist es ihr eigenes Wort und `part` sagt bis zur Auflösung `CREW`. `category` bekommen sie nur, wenn der Host das eingestellt hat. `result`
/// gibt es erst nach der Abstimmung, vorher erfährt niemand, wer Impostor ist.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpostorView {
    pub part: Part,
    pub word: Option<String>,
    pub category: Option<String>,
    pub fellow_impostors: Vec<String>,
    pub start_player_id: Option<PlayerId>,
    pub game_master_id: Option<PlayerId>,
    pub participant_ids: Vec<PlayerId>,
    pub voted_ids: Vec<PlayerId>,
    pub your_vote: Option<PlayerId>,
    pub result: Option<ImpostorResult>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpostorResult {
    pub impostor_ids: Vec<PlayerId>,
    pub impostor_names: Vec<String>,
    pub word: String,
    /// Nur bei Doppelgänger.
    pub impostor_word: Option<String>,
    pub category: Option<String>,
    pub impostor_caught: bool,
    pub votes: Vec<VoteCount>,
    pub scores: Vec<ImpostorScore>,
}

/// `score`: alle Runden in diesem Raum, Impostor und Doppelgänger zusammen. `gained`: nur diese Runde.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpostorScore {
    pub player_id: PlayerId,
    pub score: u32,
    pub gained: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoteCount {
    pub player_id: PlayerId,
    pub name: String,
    pub votes: usize,
}
