mod common;

use std::sync::Arc;
use std::time::Duration;

use common::*;
use werwolf::clock::ManualClock;
use werwolf::game::{BuzzerPress, BuzzerView, GameType, Room};

/// p1 (Anna) ist Host, p2 bis p4 buzzern.
fn started_at(clock: &Arc<ManualClock>, lockout: bool) -> Room {
    let mut room = room_with(clock, &["Anna", "Ben", "Cem", "Dora"]);
    room.select_game(&id("p1"), GameType::Buzzer).expect("wählbar");
    room.configure_buzzer(&id("p1"), lockout).expect("Host");
    start(&mut room, 1);
    room
}

fn started(lockout: bool) -> Room {
    started_at(&clock(), lockout)
}

fn view(room: &Room, player: &str) -> BuzzerView {
    room.view_for(&id(player))
        .expect("Ansicht")
        .buzzer
        .expect("Buzzer läuft")
}

fn press(room: &mut Room, player: &str) {
    room.press_buzzer(&id(player)).expect("Spieler darf drücken");
}

fn pressed(player: &str, rank: usize, offset_ms: i64) -> BuzzerPress {
    BuzzerPress {
        player_id: id(player),
        rank,
        offset_ms,
    }
}

#[test]
fn ohne_lockout_sieht_der_host_die_reihenfolge_mit_abstand() {
    let clock = clock();
    let mut room = started_at(&clock, false);
    press(&mut room, "p3");
    clock.advance(Duration::from_millis(132));
    press(&mut room, "p2");
    clock.advance(Duration::from_millis(40));
    press(&mut room, "p4");
    assert_eq!(
        view(&room, "p1").presses,
        [pressed("p3", 1, 0), pressed("p2", 2, 132), pressed("p4", 3, 172)]
    );
}

#[test]
fn mit_lockout_zaehlt_nur_der_erste() {
    let mut room = started(true);
    press(&mut room, "p2");
    press(&mut room, "p3");
    assert_eq!(view(&room, "p1").presses.len(), 1);
    assert!(!view(&room, "p3").can_press);
    assert_eq!(view(&room, "p3").your_rank, None);
}

#[test]
fn doppelt_druecken_zaehlt_einmal() {
    let mut room = started(false);
    press(&mut room, "p2");
    press(&mut room, "p2");
    assert_eq!(view(&room, "p1").presses.len(), 1);
    assert_eq!(view(&room, "p2").your_rank, Some(1));
}

#[test]
fn freigabe_leert_die_liste_und_entsperrt() {
    let mut room = started(true);
    press(&mut room, "p2");
    room.release_buzzer(&id("p1")).expect("Host");
    assert!(view(&room, "p1").presses.is_empty());
    assert!(view(&room, "p3").can_press);
    assert_eq!(room.round(), 2);
}

#[test]
fn host_hat_keinen_buzzer() {
    let mut room = started(false);
    assert_error(room.press_buzzer(&id("p1")), "error.buzzer.gameMasterHasNone");
    assert!(!view(&room, "p1").can_press);
}

#[test]
fn nur_der_host_gibt_frei() {
    let mut room = started(false);
    assert_error(room.release_buzzer(&id("p2")), "error.room.hostOnly");
}

#[test]
fn spieler_sehen_nicht_die_ganze_reihenfolge() {
    let mut room = started(false);
    press(&mut room, "p2");
    press(&mut room, "p3");
    let view = view(&room, "p3");
    assert!(view.presses.is_empty());
    assert_eq!(view.your_rank, Some(2));
}

#[test]
fn braucht_zwei_spieler_ohne_host() {
    let mut room = room_with(&clock(), &["Anna", "Ben"]);
    room.select_game(&id("p1"), GameType::Buzzer).expect("wählbar");
    all_ready(&mut room);
    assert_error(
        room.start(&id("p1"), &mut rng(1)),
        "hint.missingPlayersWithoutGameMaster",
    );
}

fn judge(room: &mut Room, player: &str, correct: bool) {
    room.judge_buzzer(&id("p1"), &id(player), correct).expect("Host");
}

fn score(room: &Room, player: &str) -> u32 {
    let scores = view(room, "p1").scores;
    scores
        .iter()
        .find(|s| s.player_id == id(player))
        .expect("spielt mit")
        .score
}

#[test]
fn richtig_gibt_einen_punkt_und_die_naechste_frage() {
    let mut room = started(true);
    press(&mut room, "p2");
    judge(&mut room, "p2", true);
    assert_eq!(score(&room, "p2"), 1);
    assert_eq!(room.round(), 2);
    assert!(view(&room, "p2").can_press);
    assert!(
        view(&room, "p3").scores.iter().any(|s| s.score == 1),
        "alle sehen den Stand"
    );
}

#[test]
fn falsch_laesst_mit_lockout_die_anderen_wieder_druecken() {
    let mut room = started(true);
    press(&mut room, "p2");
    judge(&mut room, "p2", false);
    assert_eq!(room.round(), 1);
    assert_eq!(score(&room, "p2"), 0);
    assert_eq!(view(&room, "p2").wrong_ids, [id("p2")]);
    assert!(!view(&room, "p2").can_press);
    press(&mut room, "p2");
    assert!(view(&room, "p1").presses.is_empty(), "wer falsch lag, ist raus");
    press(&mut room, "p3");
    assert_eq!(view(&room, "p3").your_rank, Some(1));

    room.release_buzzer(&id("p1")).expect("Host");
    assert!(view(&room, "p2").can_press);
    assert!(view(&room, "p2").wrong_ids.is_empty());
}

#[test]
fn falsch_laesst_ohne_lockout_den_naechsten_nachruecken() {
    let mut room = started(false);
    press(&mut room, "p2");
    press(&mut room, "p3");
    judge(&mut room, "p2", false);
    // Doppeltipp: p3 darf davon nichts abbekommen
    judge(&mut room, "p2", false);
    judge(&mut room, "p2", true);
    assert_eq!(view(&room, "p1").presses, [pressed("p3", 1, 0)]);
    assert_eq!(room.round(), 1);
}

#[test]
fn nur_der_host_vergibt_punkte() {
    let mut room = started(true);
    press(&mut room, "p2");
    assert_error(room.judge_buzzer(&id("p2"), &id("p2"), true), "error.room.hostOnly");
}
