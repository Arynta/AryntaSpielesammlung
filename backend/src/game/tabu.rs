//! Tabu: Die Teams sind reihum dran. Der Erklärer beschreibt Begriffe, ohne die verbotenen Wörter zu
//! sagen. Ein Aufpasser aus dem nächsten Team sieht dieselbe Karte und hat den Buzzer.

use std::time::Duration;

use chrono::{DateTime, Utc};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};

use crate::error::{GameError, GameResult};
use crate::i18n::{Language, Text};

use super::player::PlayerId;
use super::{Phase, TabuTeam, TabuView, remaining_ms};

/// Der gesuchte Begriff und die Wörter, die beim Erklären verboten sind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabuCard {
    pub word: String,
    pub forbidden: Vec<String>,
}

pub mod cards {
    use std::sync::LazyLock;

    use serde::Deserialize;

    use crate::game::data::{PerLanguage, game_data};
    use crate::i18n::Language;

    use super::TabuCard;

    #[derive(Debug, Deserialize)]
    struct Category {
        id: String,
        name: String,
        /// Speziellere Kategorien wie Valorant hakt der Host erst bewusst an.
        #[serde(default = "selected_unless_marked")]
        preselected: bool,
        cards: Vec<TabuCard>,
    }

    fn selected_unless_marked() -> bool {
        true
    }

    #[derive(Debug, Deserialize)]
    struct CardFile {
        categories: Vec<Category>,
    }

    static FILES: LazyLock<PerLanguage<CardFile>> = game_data!("tabu-cards");

    fn categories(language: Language) -> &'static [Category] {
        &LazyLock::force(&FILES).get(language).categories
    }

    /// Alle Kategorien in fester Reihenfolge, so wie sie der Host zur Auswahl sieht.
    pub fn category_ids() -> Vec<String> {
        categories(Language::De).iter().map(|c| c.id.clone()).collect()
    }

    /// Die Namen zu [`category_ids`] in derselben Reihenfolge.
    pub fn category_names(language: Language) -> Vec<String> {
        categories(language).iter().map(|c| c.name.clone()).collect()
    }

    /// Die Kategorien, die in einem neuen Raum angehakt sind.
    pub fn preselected_category_ids() -> Vec<String> {
        categories(Language::De)
            .iter()
            .filter(|c| c.preselected)
            .map(|c| c.id.clone())
            .collect()
    }

    pub fn cards_in(language: Language, category_ids: &[String]) -> Vec<&'static TabuCard> {
        categories(language)
            .iter()
            .filter(|category| category_ids.contains(&category.id))
            .flat_map(|category| &category.cards)
            .collect()
    }

    pub fn all(language: Language) -> Vec<&'static TabuCard> {
        categories(language)
            .iter()
            .flat_map(|category| &category.cards)
            .collect()
    }
}

/// So viele Karten zeigt die Liste eines Zuges höchstens. Kein Mensch schafft mehr, ein Skript blähte sonst
/// jede Nachricht an alle Handys auf.
const MAX_TURN_RESULTS: usize = 200;

/// Einstellungen, die der Host in der Lobby wählt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TabuOptions {
    turn_seconds: u32,
    auto_teams: bool,
    team_count: usize,
    target_score: u32,
}

impl Default for TabuOptions {
    fn default() -> Self {
        Self {
            turn_seconds: 60,
            auto_teams: true,
            team_count: 2,
            target_score: 30,
        }
    }
}

/// Prüft, ob eine Zahl vom Handy im erlaubten Bereich liegt. Der Fehlertext nennt die Grenzen.
fn in_range<T>(value: i32, min: T, max: T, key: &'static str) -> GameResult<T>
where
    T: TryFrom<i32> + PartialOrd + Copy + Into<crate::i18n::Arg>,
{
    T::try_from(value)
        .ok()
        .filter(|v| *v >= min && *v <= max)
        .ok_or_else(|| Text::new(key).arg(min).arg(max).into())
}

impl TabuOptions {
    pub const MIN_TURN_SECONDS: u32 = 30;
    pub const MAX_TURN_SECONDS: u32 = 180;
    pub const MIN_TEAMS: usize = 2;
    pub const MAX_TEAMS: usize = 4;
    pub const MIN_TARGET_SCORE: u32 = 10;
    pub const MAX_TARGET_SCORE: u32 = 100;
    /// Einer erklärt, mindestens einer rät.
    pub const MIN_TEAM_SIZE: usize = 2;

    pub fn new(turn_seconds: i32, auto_teams: bool, team_count: i32, target_score: i32) -> GameResult<Self> {
        Ok(Self {
            turn_seconds: in_range(
                turn_seconds,
                Self::MIN_TURN_SECONDS,
                Self::MAX_TURN_SECONDS,
                "error.tabu.turnSeconds",
            )?,
            auto_teams,
            team_count: in_range(team_count, Self::MIN_TEAMS, Self::MAX_TEAMS, "error.tabu.teamCount")?,
            target_score: in_range(
                target_score,
                Self::MIN_TARGET_SCORE,
                Self::MAX_TARGET_SCORE,
                "error.tabu.targetScore",
            )?,
        })
    }

    pub fn turn_seconds(self) -> u32 {
        self.turn_seconds
    }

    pub fn auto_teams(self) -> bool {
        self.auto_teams
    }

    pub fn team_count(self) -> usize {
        self.team_count
    }

    pub fn target_score(self) -> u32 {
        self.target_score
    }

    /// Warum mit dieser Aufteilung nicht gestartet werden kann. Teamgrößen und `unassigned` zählen nur
    /// bei selbst gewählten Teams.
    pub(super) fn problem(self, players: usize, chosen_sizes: &[usize], unassigned: usize) -> Option<Text> {
        let needed = self.team_count * Self::MIN_TEAM_SIZE;
        if players < needed {
            return Some(Text::new("hint.tabu.minPlayers").arg(self.team_count).arg(needed));
        }
        if self.auto_teams {
            return None;
        }
        match unassigned {
            0 => chosen_sizes
                .iter()
                .any(|size| *size < Self::MIN_TEAM_SIZE)
                .then(team_size_problem),
            1 => Some(Text::new("hint.tabu.oneUnassigned")),
            count => Some(Text::new("hint.tabu.unassigned").arg(count)),
        }
    }
}

fn team_size_problem() -> Text {
    Text::new("hint.tabu.teamSize").arg(TabuOptions::MIN_TEAM_SIZE)
}

/// Teamnamen stehen in den Sprachdateien unter `tabu.team.0` bis `tabu.team.3`.
fn team_name(team: usize) -> Text {
    Text::new(format!("tabu.team.{team}"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Outcome {
    Correct,
    Skipped,
    Buzzed,
}

/// Was mit einer Karte passiert ist und welches Team den Punkt bekam.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardResult {
    pub word: String,
    pub outcome: Outcome,
    pub scoring_team: Option<usize>,
}

#[derive(Debug)]
struct Team {
    members: Vec<PlayerId>,
    score: u32,
    /// Zählen nur hoch, wer dran ist ergibt sich aus dem Rest der Teamgröße.
    explainer_turns: usize,
    watcher_turns: usize,
}

#[derive(Debug)]
pub struct TabuGame {
    teams: Vec<Team>,
    options: TabuOptions,
    /// IDs der Kategorien, aus denen die Karten kommen.
    categories: Vec<String>,
    /// Sprache der Karten.
    language: Language,
    rng: StdRng,
    deck: Vec<&'static TabuCard>,
    turn_results: Vec<CardResult>,
    last_turn: Vec<CardResult>,
    phase: Phase,
    current_team: usize,
    turn: u32,
    turn_ends_at: Option<DateTime<Utc>>,
    card: Option<&'static TabuCard>,
    winner_team: Option<usize>,
}

impl TabuGame {
    pub(super) fn new(
        teams: Vec<Vec<PlayerId>>,
        options: TabuOptions,
        categories: Vec<String>,
        language: Language,
        rng: &mut impl Rng,
    ) -> GameResult<Self> {
        if teams.len() != options.team_count || teams.iter().any(|t| t.len() < TabuOptions::MIN_TEAM_SIZE) {
            return Err(team_size_problem().into());
        }
        let teams = teams
            .into_iter()
            .map(|members| Team {
                members,
                score: 0,
                explainer_turns: 0,
                watcher_turns: 0,
            })
            .collect();
        Ok(Self {
            teams,
            options,
            categories,
            language,
            rng: StdRng::from_rng(rng),
            deck: Vec::new(),
            turn_results: Vec::new(),
            last_turn: Vec::new(),
            phase: Phase::TurnReady,
            current_team: 0,
            turn: 1,
            turn_ends_at: None,
            card: None,
            winner_team: None,
        })
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn round(&self) -> u32 {
        self.turn
    }

    pub fn current_team(&self) -> usize {
        self.current_team
    }

    pub fn watcher_team(&self) -> usize {
        (self.current_team + 1) % self.teams.len()
    }

    pub fn explainer(&self) -> &PlayerId {
        let team = &self.teams[self.current_team];
        &team.members[team.explainer_turns % team.members.len()]
    }

    pub fn watcher(&self) -> &PlayerId {
        let team = &self.teams[self.watcher_team()];
        &team.members[team.watcher_turns % team.members.len()]
    }

    pub fn score(&self, team: usize) -> u32 {
        self.teams.get(team).map_or(0, |t| t.score)
    }

    pub fn winner_team(&self) -> Option<usize> {
        self.winner_team
    }

    pub fn card(&self) -> Option<&'static TabuCard> {
        self.card
    }

    pub fn turn_ends_at(&self) -> Option<DateTime<Utc>> {
        self.turn_ends_at
    }

    /// Der Erklärer (oder der Host, falls der Erklärer offline ist) startet die Uhr.
    pub(super) fn start_turn(&mut self, requester: &PlayerId, is_host: bool, now: DateTime<Utc>) -> GameResult {
        if self.phase != Phase::TurnReady {
            return Err(GameError::new("error.tabu.cannotStartTurn"));
        }
        if !is_host && requester != self.explainer() {
            return Err(GameError::new("error.tabu.explainerStarts"));
        }
        self.phase = Phase::Turn;
        self.turn_ends_at = Some(now + Duration::from_secs(self.options.turn_seconds.into()));
        self.draw_card();
        Ok(())
    }

    pub(super) fn correct(&mut self, requester: &PlayerId) -> GameResult {
        self.require_running(requester == self.explainer(), "error.tabu.onlyExplainerCorrect")?;
        let team = self.current_team;
        self.teams[team].score += 1;
        self.record(Outcome::Correct, Some(team));
        if self.teams[team].score >= self.options.target_score {
            self.winner_team = Some(team);
            self.end_turn(Phase::Result);
        } else {
            self.draw_card();
        }
        Ok(())
    }

    pub(super) fn skip(&mut self, requester: &PlayerId) -> GameResult {
        self.require_running(requester == self.explainer(), "error.tabu.onlyExplainerSkip")?;
        self.discard(Outcome::Skipped);
        Ok(())
    }

    pub(super) fn buzz(&mut self, requester: &PlayerId) -> GameResult {
        self.require_running(requester == self.watcher(), "error.tabu.onlyWatcherBuzzes")?;
        self.discard(Outcome::Buzzed);
        Ok(())
    }

    /// Dasselbe Team bleibt dran, die Punkte aus diesem Zug zählen nicht. Die Zugnummer bleibt gleich,
    /// daran erkennt die App, dass die Zeit nicht um war.
    pub(super) fn cancel_turn(&mut self, requester: &PlayerId, is_host: bool) -> GameResult {
        self.require_running(
            is_host || requester == self.explainer(),
            "error.tabu.onlyExplainerCancels",
        )?;
        for result in std::mem::take(&mut self.turn_results) {
            if let Some(team) = result.scoring_team {
                self.teams[team].score -= 1;
            }
        }
        self.phase = Phase::TurnReady;
        self.turn_ends_at = None;
        self.card = None;
        Ok(())
    }

    /// Beendet den Zug, wenn die Zeit um ist. `true`, wenn sich dadurch etwas geändert hat.
    pub(super) fn expire_turn(&mut self, now: DateTime<Utc>) -> bool {
        if self.phase != Phase::Turn || self.turn_ends_at.is_none_or(|ends_at| now < ends_at) {
            return false;
        }
        let watchers = self.watcher_team();
        self.teams[self.current_team].explainer_turns += 1;
        self.teams[watchers].watcher_turns += 1;
        self.current_team = watchers;
        self.turn += 1;
        self.end_turn(Phase::TurnReady);
        true
    }

    pub(super) fn takes_part(&self, player: &PlayerId) -> bool {
        self.teams.iter().any(|team| team.members.contains(player))
    }

    pub(super) fn view_for(&self, player: &PlayerId, now: DateTime<Utc>, viewer_language: Language) -> TabuView {
        let teams = self
            .teams
            .iter()
            .enumerate()
            .map(|(i, team)| TabuTeam {
                name: team_name(i).in_language(viewer_language),
                player_ids: team.members.clone(),
                score: team.score,
            })
            .collect();
        let sees_card = player == self.explainer() || player == self.watcher();
        TabuView {
            teams,
            current_team: self.current_team,
            watcher_team: self.watcher_team(),
            explainer_id: self.explainer().clone(),
            watcher_id: self.watcher().clone(),
            your_team: self.teams.iter().position(|t| t.members.contains(player)),
            remaining_ms: self.turn_ends_at.map_or(0, |ends_at| remaining_ms(ends_at, now)),
            turn_seconds: self.options.turn_seconds,
            target_score: self.options.target_score,
            card: self.card.filter(|_| sees_card).cloned(),
            turn_results: self.turn_results.clone(),
            last_turn: self.last_turn.clone(),
            winner_team: self.winner_team,
        }
    }

    fn require_running(&self, allowed: bool, not_allowed: &'static str) -> GameResult {
        if self.phase != Phase::Turn {
            return Err(GameError::new("error.tabu.noTurn"));
        }
        if !allowed {
            return Err(GameError::new(not_allowed));
        }
        Ok(())
    }

    /// Überspringen und Buzzer: Die Karte ist weg, aber niemand bekommt einen Punkt.
    fn discard(&mut self, outcome: Outcome) {
        self.record(outcome, None);
        self.draw_card();
    }

    /// Punkte stehen immer drin, ein abgebrochener Zug nimmt sie anhand der Liste zurück.
    fn record(&mut self, outcome: Outcome, scoring_team: Option<usize>) {
        if scoring_team.is_none() && self.turn_results.len() >= MAX_TURN_RESULTS {
            return;
        }
        if let Some(card) = self.card {
            self.turn_results.push(CardResult {
                word: card.word.clone(),
                outcome,
                scoring_team,
            });
        }
    }

    fn end_turn(&mut self, next: Phase) {
        self.last_turn = std::mem::take(&mut self.turn_results);
        self.phase = next;
        self.turn_ends_at = None;
        self.card = None;
    }

    /// Neu gemischt wird erst, wenn alle Karten einmal dran waren.
    fn draw_card(&mut self) {
        if self.deck.is_empty() {
            self.deck = cards::cards_in(self.language, &self.categories);
            self.deck.shuffle(&mut self.rng);
        }
        self.card = self.deck.pop();
    }
}
