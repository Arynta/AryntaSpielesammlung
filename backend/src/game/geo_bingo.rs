//! Geo-Bingo: Alle laufen durch Straßenbilder derselben Stadt und suchen die Motive ihrer Karte (3×3 bis
//! 6×6). Wer etwas findet, meldet die genaue Ansicht. Die anderen sehen dieselbe Stelle und stimmen ab.
//! Gewonnen hat, wer zuerst eine Reihe voll hat, sonst nach Ablauf der Zeit, wer die meisten Felder hat.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::time::Duration;

use chrono::{DateTime, Utc};
use indexmap::IndexMap;
use serde::Serialize;

use crate::error::{GameError, GameResult};
use crate::i18n::Text;

use super::player::{PlayerId, Roster, is_connected};
use super::{GeoBingoClaim, GeoBingoScore, GeoBingoView, MAX_WORD_LENGTH, Phase, StreetViewSource, remaining_ms, text};

pub const VOTE_TIME: Duration = Duration::from_secs(20);
const MAX_DECISIONS: usize = 5;
const MAX_ZOOM: f64 = 3.0;

/// Motive und Startorte aus `games/geo-bingo*.json`.
pub(super) mod data {
    use std::collections::HashSet;
    use std::sync::LazyLock;

    use rand::Rng;
    use rand::seq::{IndexedRandom, SliceRandom};
    use serde::Deserialize;

    use crate::game::data::{PerLanguage, game_data};
    use crate::i18n::Language;

    /// Mittelpunkt, um den die App das erste Straßenbild sucht.
    #[derive(Debug, Deserialize)]
    pub(in crate::game) struct Place {
        pub name: String,
        pub lat: f64,
        pub lng: f64,
    }

    #[derive(Debug, Deserialize)]
    struct DataFile {
        motifs: Vec<String>,
        places: Vec<Place>,
    }

    static FILES: LazyLock<PerLanguage<DataFile>> = game_data!("geo-bingo");

    /// `count` Motive in zufälliger Reihenfolge: zuerst die eigenen, den Rest aus der Standardliste ohne
    /// Begriffe, die schon drauf sind. Gibt es mehr eigene als Felder, entscheidet der Zufall.
    pub(in crate::game) fn pick_motifs(
        language: Language,
        own: &[String],
        count: usize,
        rng: &mut impl Rng,
    ) -> Vec<String> {
        let mut board = own.to_vec();
        board.shuffle(rng);
        board.truncate(count);
        let taken: HashSet<String> = board.iter().map(|m| m.to_lowercase()).collect();
        let mut standard = FILES.get(language).motifs.clone();
        standard.shuffle(rng);
        let missing = count - board.len();
        board.extend(
            standard
                .into_iter()
                .filter(|m| !taken.contains(&m.to_lowercase()))
                .take(missing),
        );
        board.shuffle(rng);
        board
    }

    /// Ein Ort, der in diesem Raum noch nicht dran war. Sind alle durch, geht es von vorn los.
    pub(in crate::game) fn pick_place(language: Language, used: &[String], rng: &mut impl Rng) -> &'static Place {
        let places = &LazyLock::force(&FILES).get(language).places;
        let fresh: Vec<&Place> = places.iter().filter(|p| !used.contains(&p.name)).collect();
        fresh
            .choose(rng)
            .copied()
            .or_else(|| places.choose(rng))
            .expect("die Spieldaten enthalten Orte")
    }
}

/// Einstellungen, die der Host in der Lobby wählt. `size`: Felder pro Reihe. `motifs`: eigene Begriffe,
/// die immer auf die Karte kommen, den Rest füllt die Standardliste auf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoBingoOptions {
    minutes: u32,
    size: usize,
    motifs: Vec<String>,
}

impl Default for GeoBingoOptions {
    fn default() -> Self {
        Self {
            minutes: 10,
            size: Self::MIN_SIZE,
            motifs: Vec::new(),
        }
    }
}

impl GeoBingoOptions {
    pub const MIN_MINUTES: u32 = 5;
    pub const MAX_MINUTES: u32 = 30;
    pub const MIN_SIZE: usize = 3;
    /// Die Standardliste hat 40 Begriffe, für 6×6 reicht sie also immer zum Auffüllen.
    pub const MAX_SIZE: usize = 6;
    pub const MAX_MOTIFS: usize = Self::MAX_SIZE * Self::MAX_SIZE;
    pub const MAX_MOTIF_LENGTH: usize = MAX_WORD_LENGTH;

    pub fn new(minutes: i32, size: i32, motifs: &[String]) -> GameResult<Self> {
        Self::default().with_time_and_size(minutes, size)?.with_motifs(motifs)
    }

    pub fn minutes(&self) -> u32 {
        self.minutes
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn motifs(&self) -> &[String] {
        &self.motifs
    }

    pub(super) fn with_time_and_size(&self, minutes: i32, size: i32) -> GameResult<Self> {
        let minutes = u32::try_from(minutes)
            .ok()
            .filter(|m| (Self::MIN_MINUTES..=Self::MAX_MINUTES).contains(m))
            .ok_or_else(|| {
                GameError::from(
                    Text::new("error.geoBingo.minutes")
                        .arg(Self::MIN_MINUTES)
                        .arg(Self::MAX_MINUTES),
                )
            })?;
        let size = usize::try_from(size)
            .ok()
            .filter(|s| (Self::MIN_SIZE..=Self::MAX_SIZE).contains(s))
            .ok_or_else(|| GameError::from(Text::new("error.geoBingo.size").arg(Self::MIN_SIZE).arg(Self::MAX_SIZE)))?;
        Ok(Self {
            minutes,
            size,
            motifs: self.motifs.clone(),
        })
    }

    /// Leere Einträge fallen weg. Groß- und Kleinschreibung zählt beim Vergleich nicht.
    pub(super) fn with_motifs(&self, raw: &[String]) -> GameResult<Self> {
        let mut motifs = Vec::new();
        let mut seen = HashSet::new();
        for motif in raw.iter().map(|entry| text::normalize(entry)).filter(|m| !m.is_empty()) {
            if text::length(&motif) > Self::MAX_MOTIF_LENGTH {
                return Err(Text::new("error.geoBingo.motifTooLong")
                    .arg(Self::MAX_MOTIF_LENGTH)
                    .into());
            }
            if !seen.insert(motif.to_lowercase()) {
                return Err(Text::new("error.geoBingo.motifTwice").arg(motif.as_str()).into());
            }
            motifs.push(motif);
        }
        if motifs.len() > Self::MAX_MOTIFS {
            return Err(Text::new("error.geoBingo.tooManyMotifs").arg(Self::MAX_MOTIFS).into());
        }
        Ok(Self {
            minutes: self.minutes,
            size: self.size,
            motifs,
        })
    }
}

/// Genau die Ansicht, die gemeldet wurde: Bild, Blickpunkt im Bild (0 bis 1) und Zoom. Bei Google ist `x`
/// die Himmelsrichtung und `y` der Blick nach oben oder unten. Ob es die Bild-ID geben kann, prüft das
/// Spiel, denn das hängt von der Quelle der Runde ab.
#[derive(Debug, Clone, PartialEq)]
pub struct Spot {
    image_id: String,
    x: f64,
    y: f64,
    zoom: f64,
}

impl Spot {
    pub fn new(image_id: impl Into<String>, x: f64, y: f64, zoom: f64) -> GameResult<Self> {
        let in_range = |value: f64, max: f64| (0.0..=max).contains(&value);
        if !in_range(x, 1.0) || !in_range(y, 1.0) || !in_range(zoom, MAX_ZOOM) {
            return Err(GameError::new("error.geoBingo.invalidView"));
        }
        Ok(Self {
            image_id: image_id.into(),
            x,
            y,
            zoom,
        })
    }
}

/// Ergebnis einer Abstimmung, damit alle sehen, was zuletzt bestätigt oder abgelehnt wurde.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub player_id: PlayerId,
    pub field: usize,
    pub accepted: bool,
}

#[derive(Debug)]
struct Claim {
    id: String,
    player: PlayerId,
    field: usize,
    spot: Spot,
    deadline: DateTime<Utc>,
    votes: IndexMap<PlayerId, bool>,
}

/// Was eine neue Runde braucht.
#[derive(Debug)]
pub(super) struct Setup {
    pub participants: Vec<PlayerId>,
    pub place: &'static data::Place,
    pub source: StreetViewSource,
    pub board: Vec<String>,
    pub size: usize,
    pub minutes: u32,
    pub round: u32,
}

#[derive(Debug)]
pub struct GeoBingoGame {
    participants: Vec<PlayerId>,
    place: &'static data::Place,
    source: StreetViewSource,
    board: Vec<String>,
    /// Felder, die zusammen eine volle Reihe ergeben: waagerecht, senkrecht und die beiden Diagonalen.
    lines: Vec<Vec<usize>>,
    round: u32,
    ends_at: DateTime<Utc>,
    found: HashMap<PlayerId, BTreeSet<usize>>,
    claims: Vec<Claim>,
    /// Neueste zuerst.
    decisions: VecDeque<Decision>,
    next_claim: u32,
    phase: Phase,
    winners: Vec<PlayerId>,
    winning_line: Option<Vec<usize>>,
}

impl GeoBingoGame {
    pub(super) fn new(setup: Setup, now: DateTime<Utc>) -> Self {
        assert_eq!(
            setup.board.len(),
            setup.size * setup.size,
            "die Karte braucht size × size Motive"
        );
        Self {
            participants: setup.participants,
            place: setup.place,
            source: setup.source,
            board: setup.board,
            lines: lines(setup.size),
            round: setup.round,
            ends_at: now + Duration::from_secs(u64::from(setup.minutes) * 60),
            found: HashMap::new(),
            claims: Vec::new(),
            decisions: VecDeque::new(),
            next_claim: 1,
            phase: Phase::GeoBingo,
            winners: Vec::new(),
            winning_line: None,
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub(super) fn claim(
        &mut self,
        player: &PlayerId,
        field: i32,
        spot: Spot,
        now: DateTime<Utc>,
        roster: &Roster,
    ) -> GameResult {
        self.require_running()?;
        self.require_participant(player)?;
        let field = usize::try_from(field)
            .ok()
            .filter(|f| *f < self.board.len())
            .ok_or_else(|| GameError::new("error.geoBingo.unknownField"))?;
        if !self.source.accepts(&spot.image_id) {
            return Err(GameError::new("error.geoBingo.unknownImage"));
        }
        if self.found.get(player).is_some_and(|fields| fields.contains(&field)) {
            return Err(GameError::new("error.geoBingo.fieldTaken"));
        }
        if self.claims.iter().any(|c| &c.player == player) {
            return Err(GameError::new("error.geoBingo.waitForVote"));
        }
        self.claims.push(Claim {
            id: format!("c{}", self.next_claim),
            player: player.clone(),
            field,
            spot,
            deadline: now + VOTE_TIME,
            votes: IndexMap::new(),
        });
        self.next_claim += 1;
        self.resolve_complete_claims(roster);
        Ok(())
    }

    /// Wer schon abgestimmt hat, kann seine Stimme nicht mehr ändern.
    pub(super) fn vote(&mut self, voter: &PlayerId, claim_id: &str, accept: bool, roster: &Roster) -> GameResult {
        self.require_running()?;
        self.require_participant(voter)?;
        let claim = self
            .claims
            .iter_mut()
            .find(|c| c.id == claim_id)
            .ok_or_else(|| GameError::new("error.geoBingo.voteClosed"))?;
        if &claim.player == voter {
            return Err(GameError::new("error.geoBingo.ownClaim"));
        }
        claim.votes.entry(voter.clone()).or_insert(accept);
        self.resolve_complete_claims(roster);
        Ok(())
    }

    /// Entscheidet Abstimmungen, bei denen alle Mitspieler online abgestimmt haben.
    pub(super) fn resolve_complete_claims(&mut self, roster: &Roster) {
        let online: Vec<PlayerId> = self
            .participants
            .iter()
            .filter(|id| is_connected(roster, id))
            .cloned()
            .collect();
        self.resolve(|claim| {
            online
                .iter()
                .filter(|id| **id != claim.player)
                .all(|id| claim.votes.contains_key(id))
        });
    }

    /// Für die Uhr im Server: Abstimmungs- und Spielzeit prüfen. `true`, wenn sich etwas geändert hat.
    pub(super) fn expire(&mut self, now: DateTime<Utc>) -> bool {
        if self.phase != Phase::GeoBingo {
            return false;
        }
        let mut changed = self.resolve(|claim| now >= claim.deadline);
        if self.phase == Phase::GeoBingo && now >= self.ends_at {
            // Offene Funde zählen noch mit den Stimmen, die bis jetzt da sind
            self.resolve(|_| true);
            if self.phase == Phase::GeoBingo {
                self.finish_by_time();
            }
            changed = true;
        }
        changed
    }

    /// Wann sich als Nächstes von selbst etwas ändert, oder `None`, wenn das Spiel vorbei ist.
    pub(super) fn next_deadline(&self) -> Option<DateTime<Utc>> {
        (self.phase == Phase::GeoBingo).then(|| {
            self.claims
                .iter()
                .map(|c| c.deadline)
                .filter(|deadline| *deadline < self.ends_at)
                .min()
                .unwrap_or(self.ends_at)
        })
    }

    pub(super) fn takes_part(&self, player: &PlayerId) -> bool {
        self.participants.contains(player)
    }

    pub(super) fn view_for(&self, player: &PlayerId, now: DateTime<Utc>) -> GeoBingoView {
        GeoBingoView {
            place: self.place.name.clone(),
            lat: self.place.lat,
            lng: self.place.lng,
            source: self.source,
            board: self.board.clone(),
            remaining_ms: remaining_ms(self.ends_at, now),
            scores: self
                .participants
                .iter()
                .map(|id| GeoBingoScore {
                    player_id: id.clone(),
                    fields: self.found.get(id).into_iter().flatten().copied().collect(),
                })
                .collect(),
            claims: self
                .claims
                .iter()
                .map(|c| GeoBingoClaim {
                    id: c.id.clone(),
                    player_id: c.player.clone(),
                    field: c.field,
                    image_id: c.spot.image_id.clone(),
                    x: c.spot.x,
                    y: c.spot.y,
                    zoom: c.spot.zoom,
                    remaining_ms: remaining_ms(c.deadline, now),
                    voted_ids: c.votes.keys().cloned().collect(),
                    your_vote: c.votes.get(player).copied(),
                })
                .collect(),
            decisions: self.decisions.iter().cloned().collect(),
            winner_ids: self.winners.clone(),
            winning_line: self.winning_line.clone(),
        }
    }

    fn resolve(&mut self, due: impl Fn(&Claim) -> bool) -> bool {
        let (due_claims, open): (Vec<Claim>, Vec<Claim>) =
            std::mem::take(&mut self.claims).into_iter().partition(|c| due(c));
        self.claims = open;
        let any = !due_claims.is_empty();
        for claim in due_claims {
            if self.phase == Phase::GeoBingo {
                self.decide(&claim);
            }
        }
        if self.phase != Phase::GeoBingo {
            self.claims.clear();
        }
        any
    }

    /// Die Mehrheit der abgegebenen Stimmen entscheidet. Bei Gleichstand oder ohne Stimmen gilt der Fund.
    fn decide(&mut self, claim: &Claim) {
        let yes = claim.votes.values().filter(|vote| **vote).count();
        let accepted = yes * 2 >= claim.votes.len();
        self.decisions.push_front(Decision {
            player_id: claim.player.clone(),
            field: claim.field,
            accepted,
        });
        self.decisions.truncate(MAX_DECISIONS);
        if !accepted {
            return;
        }
        let fields = self.found.entry(claim.player.clone()).or_default();
        fields.insert(claim.field);
        let full_line = self.lines.iter().find(|line| line.iter().all(|f| fields.contains(f)));
        if let Some(line) = full_line {
            self.winners = vec![claim.player.clone()];
            self.winning_line = Some(line.clone());
            self.phase = Phase::Result;
        }
    }

    fn finish_by_time(&mut self) {
        let count = |id: &PlayerId| self.found.get(id).map_or(0, BTreeSet::len);
        let best = self.participants.iter().map(count).max().unwrap_or(0);
        if best > 0 {
            self.winners = self
                .participants
                .iter()
                .filter(|id| count(id) == best)
                .cloned()
                .collect();
        }
        self.phase = Phase::Result;
    }

    fn require_running(&self) -> GameResult {
        if self.phase != Phase::GeoBingo {
            return Err(GameError::new("error.gameOver"));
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

/// Felder sind zeilenweise nummeriert: Zeile `r`, Spalte `c` ist `r * size + c`.
fn lines(size: usize) -> Vec<Vec<usize>> {
    let rows = (0..size).map(|r| (0..size).map(|c| r * size + c).collect());
    let columns = (0..size).map(|c| (0..size).map(|r| r * size + c).collect());
    let diagonals = [
        (0..size).map(|i| i * size + i).collect(),
        (0..size).map(|i| i * size + size - 1 - i).collect(),
    ];
    rows.chain(columns).chain(diagonals).collect()
}
