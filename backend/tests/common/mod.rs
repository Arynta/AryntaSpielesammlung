//! Gemeinsames für die Tests der Spiele.
#![allow(dead_code, reason = "jede Testdatei nutzt nur einen Teil der Helfer")]

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use rand::SeedableRng;
use rand::rngs::StdRng;
use werwolf::clock::ManualClock;
use werwolf::error::GameResult;
use werwolf::game::{MAX_PLAYERS, PlayerId, Room, RoomSettings};

pub fn clock_at(time: &str) -> Arc<ManualClock> {
    let start: DateTime<Utc> = time.parse().expect("gültige Zeit");
    Arc::new(ManualClock::new(start))
}

pub fn clock() -> Arc<ManualClock> {
    clock_at("2026-10-29T18:00:00Z")
}

pub fn id(player: &str) -> PlayerId {
    PlayerId::from(player)
}

pub fn rng(seed: u64) -> StdRng {
    StdRng::seed_from_u64(seed)
}

pub fn seconds(count: u64) -> Duration {
    Duration::from_secs(count)
}

pub fn words(entries: &[&str]) -> Vec<String> {
    entries.iter().map(|&entry| entry.to_owned()).collect()
}

/// Raum mit den genannten Spielern, `p1` ist Host.
pub fn room_with(clock: &Arc<ManualClock>, names: &[&str]) -> Room {
    room_with_settings(clock, names, RoomSettings::default())
}

pub fn room_with_settings(clock: &Arc<ManualClock>, names: &[&str], settings: RoomSettings) -> Room {
    let mut room = Room::with_settings("TEST", Arc::<ManualClock>::clone(clock), settings);
    for name in names {
        room.add_player(name).expect("Spieler passt in den Raum");
        if room.players().len() == 1 {
            // Damit auch Tests mit vielen Spielern reinpassen
            room.set_player_limit(&id("p1"), i32::try_from(MAX_PLAYERS).expect("passt"))
                .expect("Host setzt das Limit");
        }
    }
    room
}

pub fn ids(room: &Room) -> Vec<PlayerId> {
    room.players().map(|p| p.id().clone()).collect()
}

pub fn all_ready(room: &mut Room) {
    for player in ids(room) {
        room.set_ready(&player, true).expect("Bereit ist möglich");
    }
}

pub fn assert_all_ready(room: &Room, expected: bool) {
    assert!(room.players().all(|p| p.ready() == expected));
}

/// Alle bereit, dann startet der Host.
pub fn start(room: &mut Room, seed: u64) {
    all_ready(room);
    room.start(&id("p1"), &mut rng(seed)).expect("Spiel startet");
}

pub fn assert_error<T: std::fmt::Debug>(result: GameResult<T>, key: &str) {
    let error = result.expect_err("Fehler erwartet");
    assert_eq!(error.key(), key);
}
