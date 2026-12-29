use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use rand::rngs::StdRng;
use rand::{Rng, RngExt, SeedableRng};

use crate::clock::Clock;
use crate::error::{GameError, GameResult};

use super::{Room, RoomCode, RoomSettings};

/// Ohne I, L, O, 0, 1, damit man den Code gut vorlesen kann.
const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
const CODE_LENGTH: usize = 4;
const CODE_ATTEMPTS: usize = 100;
/// Schützt den kleinen Server (512 MB) davor, dass ein Skript ihn mit Räumen vollstopft.
pub const MAX_ROOMS: usize = 200;

/// Alle offenen Räume im Arbeitsspeicher. Startet der Server neu (z. B. weil Render ihn schlafen gelegt
/// hat), sind die Räume weg. Für Spieleabende reicht das.
#[derive(Debug)]
pub struct RoomRegistry {
    rooms: HashMap<RoomCode, Room>,
    /// Raumcode → Adresse, von der aus der Raum erstellt wurde. Nur für das Limit pro Adresse.
    creator_by_code: HashMap<RoomCode, String>,
    clock: Arc<dyn Clock>,
    rng: StdRng,
    settings: RoomSettings,
    /// So viele Räume darf eine Adresse gleichzeitig offen haben, damit niemand allein alle belegt.
    max_rooms_per_address: usize,
}

impl RoomRegistry {
    pub fn new(
        clock: Arc<dyn Clock>,
        rng: &mut impl Rng,
        settings: RoomSettings,
        max_rooms_per_address: usize,
    ) -> Self {
        Self {
            rooms: HashMap::new(),
            creator_by_code: HashMap::new(),
            clock,
            rng: StdRng::from_rng(rng),
            settings,
            max_rooms_per_address,
        }
    }

    /// `address`: woher die Anfrage kommt, ohne Adresse gilt kein Limit pro Adresse.
    pub fn create_room(&mut self, address: Option<&str>) -> GameResult<&mut Room> {
        if address.is_some_and(|address| self.open_rooms_of(address) >= self.max_rooms_per_address) {
            return Err(GameError::new("error.rooms.tooManyFromAddress"));
        }
        if self.rooms.len() >= MAX_ROOMS && !self.remove_abandoned_room() {
            return Err(GameError::new("error.rooms.tooMany"));
        }
        let rng = &mut self.rng;
        let code = (0..CODE_ATTEMPTS)
            .map(|_| random_code(rng))
            .find(|code| !self.rooms.contains_key(code))
            .ok_or_else(|| GameError::new("error.rooms.noFreeCode"))?;
        if let Some(address) = address {
            self.creator_by_code.insert(code.clone(), address.to_owned());
        }
        let room = Room::with_settings(code.clone(), Arc::clone(&self.clock), self.settings.clone());
        Ok(self.rooms.entry(code).or_insert(room))
    }

    /// Sucht nach dem Code, wie ihn jemand eingetippt hat.
    pub fn require(&mut self, typed_code: &str) -> GameResult<&mut Room> {
        let code = RoomCode::from(typed_code.trim().to_uppercase());
        self.get_mut(&code).ok_or_else(|| GameError::new("error.rooms.unknown"))
    }

    pub fn contains(&self, code: &RoomCode) -> bool {
        self.rooms.contains_key(code)
    }

    pub fn get_mut(&mut self, code: &RoomCode) -> Option<&mut Room> {
        self.rooms.get_mut(code)
    }

    pub fn remove_if_empty(&mut self, code: &RoomCode) {
        if self.rooms.get(code).is_some_and(Room::is_empty) {
            self.remove(code);
        }
    }

    fn remove(&mut self, code: &RoomCode) {
        self.rooms.remove(code);
        self.creator_by_code.remove(code);
    }

    /// Macht im vollen Server Platz: Von den Räumen ohne Verbindung weicht einer der Adresse, die davon die
    /// meisten hat, und dort der älteste. So trifft es zuerst ein Skript und nicht eine Runde in der Pause.
    fn remove_abandoned_room(&mut self) -> bool {
        let abandoned: Vec<&Room> = self.rooms.values().filter(|r| !r.has_connected_players()).collect();
        let creator = |room: &Room| self.creator_by_code.get(room.code());
        let mut rooms_by_creator: HashMap<Option<&String>, usize> = HashMap::new();
        for room in &abandoned {
            *rooms_by_creator.entry(creator(room)).or_insert(0) += 1;
        }
        let code = abandoned
            .iter()
            .max_by_key(|room| (rooms_by_creator[&creator(room)], Reverse(room.last_activity())))
            .map(|room| room.code().clone());
        if let Some(code) = &code {
            self.remove(code);
        }
        code.is_some()
    }

    /// Wirft Räume weg, in denen länger nichts passiert ist. Gibt die Anzahl entfernter Räume zurück.
    pub fn remove_idle_rooms(&mut self, max_idle: Duration) -> usize {
        let cutoff = self.clock.now() - max_idle;
        let before = self.rooms.len();
        self.rooms.retain(|_, room| room.last_activity() >= cutoff);
        self.creator_by_code.retain(|code, _| self.rooms.contains_key(code));
        before - self.rooms.len()
    }

    pub fn len(&self) -> usize {
        self.rooms.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rooms.is_empty()
    }

    /// Zählt nur Räume, in denen noch jemand verbunden ist. Sonst sperrten verlassene Räume eine Adresse
    /// stundenlang, und hinter Mobilfunk-Anbietern teilen sich viele Menschen eine Adresse.
    fn open_rooms_of(&self, address: &str) -> usize {
        self.creator_by_code
            .iter()
            .filter(|(_, creator)| *creator == address)
            .filter(|(code, _)| self.rooms.get(*code).is_some_and(Room::has_connected_players))
            .count()
    }
}

fn random_code(rng: &mut impl Rng) -> RoomCode {
    let code: String = (0..CODE_LENGTH)
        .map(|_| char::from(CODE_ALPHABET[rng.random_range(0..CODE_ALPHABET.len())]))
        .collect();
    RoomCode::from(code)
}
