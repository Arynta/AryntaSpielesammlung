//! Punktlandung: Einer sieht zwischen zwei Gegensätzen ein geheimes Ziel und gibt dazu einen Hinweis.
//! Alle anderen stellen ihren Zeiger dorthin, wo sie das Ziel vermuten. Je näher, desto mehr Punkte.

use std::collections::HashMap;

use indexmap::IndexMap;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt, SeedableRng};
use serde::Deserialize;

use crate::error::{GameError, GameResult};
use crate::i18n::Text;

use super::player::{PlayerId, Roster, is_connected};
use super::{Phase, PunktlandungScore, PunktlandungTip, PunktlandungView, text};

/// Zwei Gegensätze, die Enden der Skala.
#[derive(Debug, PartialEq, Eq, Deserialize)]
pub struct OppositePair {
    pub left: String,
    pub right: String,
}

pub mod opposite_pairs {
    use std::sync::LazyLock;

    use rand::Rng;
    use rand::seq::SliceRandom;
    use serde::Deserialize;

    use crate::game::data::{PerLanguage, game_data};
    use crate::i18n::Language;

    use super::OppositePair;

    #[derive(Debug, Deserialize)]
    struct PairFile {
        pairs: Vec<OppositePair>,
    }

    static FILES: LazyLock<PerLanguage<PairFile>> = game_data!("punktlandung-pairs");

    pub fn all(language: Language) -> &'static [OppositePair] {
        &LazyLock::force(&FILES).get(language).pairs
    }

    /// Zieht `count` Paare, die noch nicht dran waren. Reichen die nicht, kommen auch alte wieder.
    pub(in crate::game) fn pick(
        language: Language,
        count: usize,
        used: &[String],
        rng: &mut impl Rng,
    ) -> Vec<&'static OppositePair> {
        let (mut old, mut fresh): (Vec<_>, Vec<_>) = all(language).iter().partition(|p| used.contains(&p.left));
        fresh.shuffle(rng);
        old.shuffle(rng);
        fresh.append(&mut old);
        fresh.truncate(count);
        fresh
    }
}

/// Einstellungen, die der Host in der Lobby wählt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunktlandungOptions {
    clues_per_player: usize,
}

impl Default for PunktlandungOptions {
    fn default() -> Self {
        Self { clues_per_player: 2 }
    }
}

impl PunktlandungOptions {
    pub const MIN_CLUES: usize = 1;
    pub const MAX_CLUES: usize = 3;
    pub const MAX_CLUE_LENGTH: usize = 40;

    pub fn new(clues_per_player: i32) -> GameResult<Self> {
        let clues_per_player = usize::try_from(clues_per_player)
            .ok()
            .filter(|c| (Self::MIN_CLUES..=Self::MAX_CLUES).contains(c))
            .ok_or_else(|| {
                GameError::from(
                    Text::new("error.punktlandung.clueCount")
                        .arg(Self::MIN_CLUES)
                        .arg(Self::MAX_CLUES),
                )
            })?;
        Ok(Self { clues_per_player })
    }

    pub fn clues_per_player(self) -> usize {
        self.clues_per_player
    }
}

/// Stelle auf der Skala: 0 ganz links, 100 ganz rechts.
type Position = u32;

const SCALE_END: Position = 100;
/// Größter Abstand zum Ziel und die Punkte dafür, das Beste zuerst. Gleiche Werte in der App
/// (`PunktlandungRules`), sie zeichnet danach die Streifen.
const ZONES: [(u32, u32); 3] = [(3, 4), (9, 3), (15, 2)];

#[derive(Debug)]
pub struct PunktlandungGame {
    /// In dieser Reihenfolge geben die Spieler ihre Hinweise.
    participants: Vec<PlayerId>,
    /// Ein Paar pro Hinweis.
    pairs: Vec<&'static OppositePair>,
    rng: StdRng,
    scores: HashMap<PlayerId, u32>,
    target: Position,
    clue: Option<String>,
    tips: IndexMap<PlayerId, Position>,
    /// Punkte aus der gerade aufgelösten Runde.
    gained: HashMap<PlayerId, u32>,
    index: usize,
    phase: Phase,
}

impl PunktlandungGame {
    pub(super) fn new(
        mut participants: Vec<PlayerId>,
        pairs: Vec<&'static OppositePair>,
        rng: &mut impl Rng,
    ) -> GameResult<Self> {
        if pairs.is_empty() || participants.is_empty() {
            return Err(GameError::new("error.punktlandung.noPairs"));
        }
        let mut rng = StdRng::from_rng(rng);
        participants.shuffle(&mut rng);
        let target = draw_target(&mut rng);
        Ok(Self {
            participants,
            pairs,
            rng,
            scores: HashMap::new(),
            target,
            clue: None,
            tips: IndexMap::new(),
            gained: HashMap::new(),
            index: 0,
            phase: Phase::Writing,
        })
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Die Nummer des aktuellen Hinweises, ab 1.
    pub fn round(&self) -> u32 {
        u32::try_from(self.index + 1).unwrap_or(u32::MAX)
    }

    pub fn target(&self) -> u32 {
        self.target
    }

    pub fn score(&self, player: &PlayerId) -> u32 {
        self.scores.get(player).copied().unwrap_or(0)
    }

    pub fn clue_giver(&self) -> &PlayerId {
        &self.participants[self.index % self.participants.len()]
    }

    pub(super) fn submit_clue(&mut self, player: &PlayerId, raw: &str) -> GameResult {
        self.require_phase(Phase::Writing, "error.punktlandung.notWriting")?;
        self.require_participant(player)?;
        if player != self.clue_giver() {
            return Err(GameError::new("error.punktlandung.notYourClue"));
        }
        let clue = text::normalize(raw);
        if clue.is_empty() {
            return Err(GameError::new("error.punktlandung.emptyClue"));
        }
        if text::length(&clue) > PunktlandungOptions::MAX_CLUE_LENGTH {
            return Err(Text::new("error.punktlandung.clueTooLong")
                .arg(PunktlandungOptions::MAX_CLUE_LENGTH)
                .into());
        }
        self.clue = Some(clue);
        self.phase = Phase::Guessing;
        Ok(())
    }

    /// Zeiger setzen oder ändern, solange noch nicht alle fertig sind.
    pub(super) fn tip(&mut self, player: &PlayerId, position: i32, roster: &Roster) -> GameResult {
        self.require_phase(Phase::Guessing, "error.punktlandung.notGuessing")?;
        self.require_participant(player)?;
        if player == self.clue_giver() {
            return Err(GameError::new("error.punktlandung.ownClue"));
        }
        let position = Position::try_from(position)
            .ok()
            .filter(|position| *position <= SCALE_END)
            .ok_or_else(|| GameError::new("error.punktlandung.unknownPosition"))?;
        self.tips.insert(player.clone(), position);
        self.close_stage_if_complete(roster);
        Ok(())
    }

    /// Löst auf, sobald alle verbundenen Mitspieler getippt haben. Auch aufrufen, wenn jemand offline geht.
    pub(super) fn close_stage_if_complete(&mut self, roster: &Roster) {
        let everyone_tipped = self
            .participants
            .iter()
            .filter(|id| *id != self.clue_giver() && is_connected(roster, id))
            .all(|id| self.tips.contains_key(id));
        if self.phase == Phase::Guessing && !self.tips.is_empty() && everyone_tipped {
            self.reveal();
        }
    }

    /// Ohne Hinweis entfällt die Runde, sonst wird ohne die fehlenden Tipps aufgelöst.
    pub(super) fn skip_waiting(&mut self) -> GameResult {
        match self.phase {
            Phase::Writing if self.is_last_round() => self.phase = Phase::Result,
            Phase::Writing => self.start_next_round(),
            Phase::Guessing => self.reveal(),
            _ => return Err(GameError::new("error.punktlandung.nobodyToWaitFor")),
        }
        Ok(())
    }

    pub(super) fn next_round(&mut self) -> GameResult {
        self.require_phase(Phase::Reveal, "error.punktlandung.notRevealed")?;
        self.start_next_round();
        Ok(())
    }

    fn start_next_round(&mut self) {
        self.index += 1;
        self.target = draw_target(&mut self.rng);
        self.clue = None;
        self.tips.clear();
        self.gained.clear();
        self.phase = Phase::Writing;
    }

    /// Jeder bekommt Punkte nach Abstand, der Hinweisgeber den gerundeten Durchschnitt der anderen.
    /// Zu zweit geht er leer aus, sonst hätten beide immer gleich viele Punkte.
    fn reveal(&mut self) {
        self.gained = self
            .tips
            .iter()
            .map(|(player, position)| (player.clone(), points_for(position.abs_diff(self.target))))
            .collect();
        if self.participants.len() > 2
            && let Some(average) = rounded_average(self.gained.values().copied())
        {
            self.gained.insert(self.clue_giver().clone(), average);
        }
        for (player, points) in &self.gained {
            *self.scores.entry(player.clone()).or_insert(0) += points;
        }
        self.phase = if self.is_last_round() {
            Phase::Result
        } else {
            Phase::Reveal
        };
    }

    fn is_last_round(&self) -> bool {
        self.index + 1 == self.pairs.len()
    }

    pub(super) fn takes_part(&self, player: &PlayerId) -> bool {
        self.participants.contains(player)
    }

    pub(super) fn view_for(&self, player: &PlayerId) -> PunktlandungView {
        let revealed = matches!(self.phase, Phase::Reveal | Phase::Result);
        let knows_target = revealed || player == self.clue_giver();
        let pair = self.pairs[self.index];
        PunktlandungView {
            round_number: self.round(),
            round_count: self.pairs.len(),
            left: pair.left.clone(),
            right: pair.right.clone(),
            clue_giver_id: self.clue_giver().clone(),
            clue: self.clue.clone(),
            target: knows_target.then_some(self.target),
            participant_ids: self.participants.clone(),
            tipped_ids: self.tips.keys().cloned().collect(),
            your_tip: self.tips.get(player).copied(),
            tips: if revealed { self.revealed_tips() } else { Vec::new() },
            scores: self
                .participants
                .iter()
                .map(|id| PunktlandungScore {
                    player_id: id.clone(),
                    score: self.score(id),
                    gained: self.gained.get(id).copied().unwrap_or(0),
                })
                .collect(),
        }
    }

    fn revealed_tips(&self) -> Vec<PunktlandungTip> {
        self.tips
            .iter()
            .map(|(player, position)| PunktlandungTip {
                player_id: player.clone(),
                position: *position,
            })
            .collect()
    }

    fn require_phase(&self, expected: Phase, message: &'static str) -> GameResult {
        if self.phase != expected {
            return Err(GameError::new(message));
        }
        Ok(())
    }

    fn require_participant(&self, player: &PlayerId) -> GameResult {
        if !self.participants.contains(player) {
            return Err(GameError::new("error.notInRound"));
        }
        Ok(())
    }
}

fn draw_target(rng: &mut impl Rng) -> Position {
    rng.random_range(0..=SCALE_END)
}

fn points_for(distance: u32) -> u32 {
    ZONES
        .into_iter()
        .find(|(farthest, _)| distance <= *farthest)
        .map_or(0, |(_, points)| points)
}

fn rounded_average(points: impl ExactSizeIterator<Item = u32>) -> Option<u32> {
    let count = u32::try_from(points.len()).ok().filter(|count| *count > 0)?;
    Some((points.sum::<u32>() + count / 2) / count)
}
