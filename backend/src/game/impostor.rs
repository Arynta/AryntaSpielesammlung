//! Impostor: Alle kennen dasselbe Wort, nur die Impostor nicht. Hinweise und Diskussion laufen am Tisch,
//! abgestimmt wird im Handy. Doppelgänger läuft genauso, nur bekommen die Impostor ein ähnliches Wort und
//! wissen nicht, dass sie Impostor sind.

use std::collections::HashMap;

use indexmap::IndexMap;
use rand::seq::{IndexedRandom, SliceRandom};
use rand::{Rng, RngExt};
use serde::{Deserialize, Serialize};

use crate::error::{GameError, GameResult};
use crate::i18n::{Language, Text};

use super::player::{PlayerId, Roster, is_connected, name_of};
use super::{GameType, ImpostorResult, ImpostorScore, ImpostorView, MAX_PLAYERS, Phase, VoteCount};

/// Die eingebaute Wortliste. Kategorien heißen in jeder Sprache anders, deshalb wählt der Host sie
/// über ihre ID.
pub mod impostor_words {
    use std::sync::LazyLock;

    use serde::Deserialize;

    use crate::game::data::{PerLanguage, game_data};
    use crate::i18n::Language;

    use super::SecretWord;

    #[derive(Debug, Deserialize)]
    struct Category {
        id: String,
        name: String,
        words: Vec<String>,
        pairs: Vec<(String, String)>,
        /// Speziellere Kategorien wie Minecraft hakt der Host erst bewusst an.
        #[serde(default = "selected_unless_marked")]
        preselected: bool,
    }

    fn selected_unless_marked() -> bool {
        true
    }

    #[derive(Debug, Deserialize)]
    struct WordFile {
        categories: Vec<Category>,
    }

    static FILES: LazyLock<PerLanguage<WordFile>> = game_data!("impostor-words");

    /// Alle Kategorien in fester Reihenfolge, so wie sie der Host zur Auswahl sieht.
    pub fn category_ids() -> Vec<String> {
        FILES
            .get(Language::De)
            .categories
            .iter()
            .map(|c| c.id.clone())
            .collect()
    }

    /// Die Kategorien, die in einem neuen Raum angehakt sind.
    pub fn preselected_category_ids() -> Vec<String> {
        FILES
            .get(Language::De)
            .categories
            .iter()
            .filter(|c| c.preselected)
            .map(|c| c.id.clone())
            .collect()
    }

    /// Die Namen zu [`category_ids`] in derselben Reihenfolge.
    pub fn category_names(language: Language) -> Vec<String> {
        FILES.get(language).categories.iter().map(|c| c.name.clone()).collect()
    }

    pub fn words_in(language: Language, category_ids: &[String]) -> Vec<SecretWord> {
        FILES
            .get(language)
            .categories
            .iter()
            .filter(|category| category_ids.contains(&category.id))
            .flat_map(|category| {
                category.words.iter().map(|word| SecretWord {
                    word: word.clone(),
                    category: Some(category.name.clone()),
                    impostor_word: None,
                })
            })
            .collect()
    }

    /// Alle Wörter der Kategorie mit diesem Namen, auch die aus ihren Paaren, jedes nur einmal.
    pub fn all_words_of(language: Language, category_name: &str) -> Vec<String> {
        let Some(category) = FILES.get(language).categories.iter().find(|c| c.name == category_name) else {
            return Vec::new();
        };
        let pair_words = category.pairs.iter().flat_map(|(word, partner)| [word, partner]);
        let mut words: Vec<String> = category.words.iter().chain(pair_words).cloned().collect();
        words.sort();
        words.dedup();
        words
    }

    /// Alle Wörter dieser Kategorien, auch die aus ihren Paaren, jedes nur einmal.
    pub fn all_words_in(language: Language, category_ids: &[String]) -> Vec<String> {
        let mut words: Vec<String> = FILES
            .get(language)
            .categories
            .iter()
            .filter(|category| category_ids.contains(&category.id))
            .flat_map(|category| {
                let pair_words = category.pairs.iter().flat_map(|(word, partner)| [word, partner]);
                category.words.iter().chain(pair_words).cloned()
            })
            .collect();
        words.sort();
        words.dedup();
        words
    }

    /// Die Wortpaare für Doppelgänger, das erste Wort jeweils für die Crew.
    pub fn pairs_in(language: Language, category_ids: &[String]) -> Vec<SecretWord> {
        FILES
            .get(language)
            .categories
            .iter()
            .filter(|category| category_ids.contains(&category.id))
            .flat_map(|category| {
                category.pairs.iter().map(|(word, impostor_word)| SecretWord {
                    word: word.clone(),
                    category: Some(category.name.clone()),
                    impostor_word: Some(impostor_word.clone()),
                })
            })
            .collect()
    }
}

/// Ein geheimes Wort. `category` fehlt, wenn der Host es selbst eingegeben hat. `impostor_word` gibt es
/// nur bei Doppelgänger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretWord {
    pub word: String,
    pub category: Option<String>,
    pub impostor_word: Option<String>,
}

impl SecretWord {
    /// Ein zufälliges Wort aus den gewählten Kategorien, das noch nicht in `already_used` steht.
    /// Sind dort alle verbraucht, geht es in diesen Kategorien von vorne los.
    pub(super) fn pick(
        language: Language,
        category_ids: &[String],
        already_used: &[String],
        rng: &mut impl Rng,
    ) -> GameResult<Self> {
        Self::pick_unused(&impostor_words::words_in(language, category_ids), already_used, rng)
    }

    /// Wie [`Self::pick`], aber ein Wortpaar für Doppelgänger. Welches Wort die Crew bekommt, ist Zufall.
    pub(super) fn pick_pair(
        language: Language,
        category_ids: &[String],
        already_used: &[String],
        rng: &mut impl Rng,
    ) -> GameResult<Self> {
        let mut pair = Self::pick_unused(&impostor_words::pairs_in(language, category_ids), already_used, rng)?;
        if rng.random_bool(0.5) {
            pair.swap_words();
        }
        Ok(pair)
    }

    fn pick_unused(all: &[Self], already_used: &[String], rng: &mut impl Rng) -> GameResult<Self> {
        let unused: Vec<&Self> = all.iter().filter(|w| !already_used.contains(&w.word)).collect();
        let candidates = if unused.is_empty() {
            all.iter().collect()
        } else {
            unused
        };
        candidates
            .choose(rng)
            .map(|&word| word.clone())
            .ok_or_else(|| GameError::new("error.impostor.noCategory"))
    }

    /// Ersetzt das Gegenstück je nach Stufe durch ein zufälliges anderes Wort. Das bisherige
    /// Gegenstück kann dabei wieder gezogen werden.
    pub(super) fn draw_impostor_word(
        &mut self,
        distance: ImpostorWordDistance,
        language: Language,
        category_ids: &[String],
        rng: &mut impl Rng,
    ) {
        let pool = match distance {
            ImpostorWordDistance::Pair => return,
            ImpostorWordDistance::Category => {
                let Some(category) = &self.category else { return };
                impostor_words::all_words_of(language, category)
            }
            ImpostorWordDistance::Any => impostor_words::all_words_in(language, category_ids),
            ImpostorWordDistance::Mixed => {
                let picked = ImpostorWordDistance::FIXED[rng.random_range(0..ImpostorWordDistance::FIXED.len())];
                return self.draw_impostor_word(picked, language, category_ids, rng);
            }
        };
        let others: Vec<&String> = pool.iter().filter(|word| **word != self.word).collect();
        if let Some(&word) = others.choose(rng) {
            self.impostor_word = Some(word.clone());
        }
    }

    fn swap_words(&mut self) {
        if let Some(impostor_word) = self.impostor_word.as_mut() {
            std::mem::swap(&mut self.word, impostor_word);
        }
    }
}

/// Nur Doppelgänger: wie nah das Wort des Impostors am Wort der anderen liegt.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImpostorWordDistance {
    /// Das Gegenstück aus dem Wortpaar.
    #[default]
    Pair,
    /// Irgendein Wort derselben Kategorie.
    Category,
    /// Irgendein Wort aus den angehakten Kategorien.
    Any,
    /// Jede Runde eine der drei anderen Stufen, verraten wird sie nicht.
    Mixed,
}

impl ImpostorWordDistance {
    const FIXED: [Self; 3] = [Self::Pair, Self::Category, Self::Any];
}

/// Einstellungen einer Runde, die der Host in der Lobby wählt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImpostorOptions {
    impostor_count: usize,
    pub(super) impostor_sees_category: bool,
    random_start_player: bool,
    pub(super) impostors_see_each_other: bool,
    pub(super) impostor_word_distance: ImpostorWordDistance,
}

impl Default for ImpostorOptions {
    fn default() -> Self {
        Self {
            impostor_count: 1,
            impostor_sees_category: true,
            random_start_player: true,
            impostors_see_each_other: true,
            impostor_word_distance: ImpostorWordDistance::Pair,
        }
    }
}

impl ImpostorOptions {
    /// Im vollen Raum können alle Impostor sein.
    pub const MAX_IMPOSTORS: usize = MAX_PLAYERS;

    pub fn new(impostor_count: i32, impostor_sees_category: bool, random_start_player: bool) -> GameResult<Self> {
        let impostor_count = usize::try_from(impostor_count)
            .ok()
            .filter(|count| (1..=Self::MAX_IMPOSTORS).contains(count))
            .ok_or_else(|| GameError::from(Text::new("error.impostor.count").arg(Self::MAX_IMPOSTORS)))?;
        Ok(Self {
            impostor_count,
            impostor_sees_category,
            random_start_player,
            impostors_see_each_other: true,
            impostor_word_distance: ImpostorWordDistance::Pair,
        })
    }

    pub fn impostor_count(self) -> usize {
        self.impostor_count
    }

    pub fn impostor_sees_category(self) -> bool {
        self.impostor_sees_category
    }

    pub fn random_start_player(self) -> bool {
        self.random_start_player
    }

    pub fn impostors_see_each_other(self) -> bool {
        self.impostors_see_each_other
    }

    pub fn impostor_word_distance(self) -> ImpostorWordDistance {
        self.impostor_word_distance
    }

    /// Jeder Impostor braucht einen Platz, auch alle dürfen es sein.
    pub fn min_participants(self) -> usize {
        GameType::Impostor.min_players().max(self.impostor_count)
    }

    /// Warum mit so vielen Mitspielern nicht gespielt werden kann.
    pub(super) fn problem(self, participants: usize) -> Option<Text> {
        let needed = self.min_participants();
        if participants >= needed {
            return None;
        }
        Some(match self.impostor_count {
            1 => Text::new("hint.impostor.minPlayers").arg(needed),
            count => Text::new("hint.impostor.minPlayersFor").arg(count).arg(needed),
        })
    }
}

/// Was ein Spieler in dieser Runde ist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Part {
    Crew,
    Impostor,
    /// Der Host hat ein eigenes Wort vorgegeben und spielt deshalb nicht mit.
    GameMaster,
}

/// Für die eigene Stimme auf einen Impostor.
const POINTS_FOR_RIGHT_VOTE: u32 = 1;
/// Für jeden Impostor, wenn keiner erwischt wurde.
const POINTS_FOR_ESCAPE: u32 = 2;

#[derive(Debug)]
pub struct ImpostorGame {
    participants: Vec<PlayerId>,
    game_master: Option<PlayerId>,
    impostors: Vec<PlayerId>,
    start_player: Option<PlayerId>,
    secret: SecretWord,
    impostor_sees_category: bool,
    impostors_see_each_other: bool,
    round: u32,
    /// Wähler → Ziel, in der Reihenfolge der ersten Stimme.
    votes: IndexMap<PlayerId, PlayerId>,
    phase: Phase,
}

impl ImpostorGame {
    /// `participants` sind alle, die mitspielen (ohne Spielleitung).
    pub(super) fn new(
        participants: Vec<PlayerId>,
        game_master: Option<PlayerId>,
        secret: SecretWord,
        options: ImpostorOptions,
        round: u32,
        rng: &mut impl Rng,
    ) -> GameResult<Self> {
        if let Some(problem) = options.problem(participants.len()) {
            return Err(problem.into());
        }
        let mut shuffled = participants.clone();
        shuffled.shuffle(rng);
        let impostors = shuffled[..options.impostor_count].to_vec();
        // Aus allen, sonst wüsste jeder: Wer anfängt, ist kein Impostor
        let start_player = if options.random_start_player {
            participants.choose(rng).cloned()
        } else {
            None
        };
        Ok(Self {
            impostors,
            participants,
            game_master,
            start_player,
            secret,
            impostor_sees_category: options.impostor_sees_category,
            impostors_see_each_other: options.impostors_see_each_other,
            round,
            votes: IndexMap::new(),
            phase: Phase::Word,
        })
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn impostors(&self) -> &[PlayerId] {
        &self.impostors
    }

    pub fn start_player(&self) -> Option<&PlayerId> {
        self.start_player.as_ref()
    }

    pub fn secret(&self) -> &SecretWord {
        &self.secret
    }

    pub fn game_type(&self) -> GameType {
        if self.secret.impostor_word.is_some() {
            GameType::Doppelgaenger
        } else {
            GameType::Impostor
        }
    }

    pub(super) fn start_voting(&mut self, roster: &Roster) -> GameResult {
        if self.phase != Phase::Word {
            return Err(GameError::new("error.impostor.votingStarted"));
        }
        self.phase = Phase::Voting;
        self.close_voting_if_complete(roster);
        Ok(())
    }

    /// Eine Stimme abgeben oder ändern. Sind alle verbundenen Mitspieler fertig, folgt die Auflösung.
    pub(super) fn vote(&mut self, voter: &PlayerId, target: &PlayerId, roster: &Roster) -> GameResult {
        if self.phase != Phase::Voting {
            return Err(GameError::new("error.impostor.noVoting"));
        }
        if !self.participants.contains(voter) {
            return Err(GameError::new("error.notInRound"));
        }
        if voter == target {
            return Err(GameError::new("error.impostor.selfVote"));
        }
        if !self.participants.contains(target) {
            return Err(GameError::new("error.impostor.unknownTarget"));
        }
        self.votes.insert(voter.clone(), target.clone());
        self.close_voting_if_complete(roster);
        Ok(())
    }

    /// Auch aufrufen, wenn jemand offline geht: Auf ihn wird dann nicht mehr gewartet.
    pub(super) fn close_voting_if_complete(&mut self, roster: &Roster) {
        if self.phase != Phase::Voting || self.votes.is_empty() {
            return;
        }
        let everyone_voted = self
            .participants
            .iter()
            .filter(|id| is_connected(roster, id))
            .all(|id| self.votes.contains_key(id));
        if everyone_voted {
            self.phase = Phase::Result;
        }
    }

    /// Die Crew gewinnt nur, wenn ein Impostor allein die meisten Stimmen hat. Ein Gleichstand hilft
    /// den Impostorn.
    pub fn impostor_caught(&self) -> bool {
        let votes = self.votes_per_target();
        let most = votes.values().copied().max().unwrap_or(0);
        let mut leaders = votes.iter().filter(|(_, count)| **count == most).map(|(id, _)| *id);
        match (leaders.next(), leaders.next()) {
            (Some(leader), None) => self.impostors.contains(leader),
            _ => false,
        }
    }

    /// Punkte für diese Runde, vor der Auflösung überall 0.
    pub fn points_of(&self, player: &PlayerId) -> u32 {
        if self.phase != Phase::Result {
            return 0;
        }
        if self.impostors.contains(player) {
            return if self.impostor_caught() { 0 } else { POINTS_FOR_ESCAPE };
        }
        match self.votes.get(player) {
            Some(target) if self.impostors.contains(target) => POINTS_FOR_RIGHT_VOTE,
            _ => 0,
        }
    }

    pub(super) fn has_game_master(&self) -> bool {
        self.game_master.is_some()
    }

    pub(super) fn takes_part(&self, player: &PlayerId) -> bool {
        self.participants.contains(player) || self.game_master.as_ref() == Some(player)
    }

    /// `earlier_scores` sind die Punkte aus den Runden davor.
    pub(super) fn view_for(
        &self,
        player: &PlayerId,
        roster: &Roster,
        earlier_scores: &HashMap<PlayerId, u32>,
    ) -> ImpostorView {
        let part = self.visible_part(player);
        let is_impostor = part == Part::Impostor;
        let fellow_impostors = if is_impostor && self.impostors_see_each_other {
            self.participants
                .iter()
                .filter(|id| self.impostors.contains(id) && *id != player)
                .map(|id| name_of(roster, id))
                .collect()
        } else {
            Vec::new()
        };
        ImpostorView {
            part,
            word: self.word_for(player),
            category: self
                .secret
                .category
                .clone()
                .filter(|_| !is_impostor || self.impostor_sees_category),
            fellow_impostors,
            start_player_id: self.start_player.clone(),
            game_master_id: self.game_master.clone(),
            participant_ids: self.participants.clone(),
            voted_ids: self.votes.keys().cloned().collect(),
            your_vote: self.votes.get(player).cloned(),
            result: (self.phase == Phase::Result).then(|| self.result(roster, earlier_scores)),
        }
    }

    fn result(&self, roster: &Roster, earlier_scores: &HashMap<PlayerId, u32>) -> ImpostorResult {
        let votes = self.votes_per_target();
        let mut tally: Vec<VoteCount> = self
            .participants
            .iter()
            .map(|id| VoteCount {
                player_id: id.clone(),
                name: name_of(roster, id),
                votes: votes.get(id).copied().unwrap_or(0),
            })
            .collect();
        tally.sort_by_key(|entry| std::cmp::Reverse(entry.votes));
        let impostors: Vec<PlayerId> = self
            .participants
            .iter()
            .filter(|id| self.impostors.contains(id))
            .cloned()
            .collect();
        ImpostorResult {
            impostor_names: impostors.iter().map(|id| name_of(roster, id)).collect(),
            impostor_ids: impostors,
            word: self.secret.word.clone(),
            impostor_word: self.secret.impostor_word.clone(),
            category: self.secret.category.clone(),
            impostor_caught: self.impostor_caught(),
            votes: tally,
            scores: self.scores(roster, earlier_scores),
        }
    }

    /// In Beitrittsreihenfolge. Auch die Spielleitung steht drin, sie hat vielleicht Punkte aus früheren Runden.
    fn scores(&self, roster: &Roster, earlier_scores: &HashMap<PlayerId, u32>) -> Vec<ImpostorScore> {
        roster
            .keys()
            .filter(|id| self.takes_part(id))
            .map(|id| {
                let gained = self.points_of(id);
                ImpostorScore {
                    player_id: id.clone(),
                    score: earlier_scores.get(id).copied().unwrap_or(0) + gained,
                    gained,
                }
            })
            .collect()
    }

    fn votes_per_target(&self) -> HashMap<&PlayerId, usize> {
        let mut votes = HashMap::new();
        for target in self.votes.values() {
            *votes.entry(target).or_insert(0) += 1;
        }
        votes
    }

    /// Bei Doppelgänger halten sich die Impostor für Crew, bis abgestimmt ist.
    fn visible_part(&self, player: &PlayerId) -> Part {
        match self.part_of(player) {
            Part::Impostor if self.secret.impostor_word.is_some() => Part::Crew,
            part => part,
        }
    }

    fn word_for(&self, player: &PlayerId) -> Option<String> {
        if self.impostors.contains(player) {
            self.secret.impostor_word.clone()
        } else {
            Some(self.secret.word.clone())
        }
    }

    fn part_of(&self, player: &PlayerId) -> Part {
        if self.game_master.as_ref() == Some(player) {
            Part::GameMaster
        } else if self.impostors.contains(player) {
            Part::Impostor
        } else {
            Part::Crew
        }
    }
}
