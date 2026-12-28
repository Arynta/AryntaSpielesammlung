//! Hilfe für die Spielleitung: wer nachts aufwacht und wer schon tot ist.

mod common;

use common::*;
use werwolf::game::{Game, GameType, NightCall, PlayerId, Room, WerwolfGame, roles};
use werwolf::i18n::Language;

/// p1 leitet, alle anderen bekommen eine Rolle.
fn led_by_host(players: usize, werewolves: i32, special: &[&str]) -> Room {
    let names: Vec<String> = (0..=players).map(|i| format!("N{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut room = room_with(&clock(), &names);
    room.select_game(&id("p1"), GameType::Werwolf).expect("wählbar");
    room.configure_werwolf(&id("p1"), Some(werewolves), Some(&words(special)), true)
        .expect("Host");
    start(&mut room, 4);
    room
}

fn calls(room: &Room, player: &str) -> Vec<NightCall> {
    room.view_for(&id(player))
        .expect("Ansicht")
        .werwolf
        .expect("läuft")
        .night_calls
}

fn called(room: &Room) -> Vec<String> {
    calls(room, "p1").into_iter().map(|c| c.role_id).collect()
}

fn next_night(room: &mut Room) {
    room.next_phase(&id("p1")).expect("Host");
    room.next_phase(&id("p1")).expect("Host");
}

fn game(room: &Room) -> &WerwolfGame {
    match room.game() {
        Some(Game::Werwolf(game)) => game,
        other => panic!("kein Werwolf: {other:?}"),
    }
}

fn holder(room: &Room, role: &str) -> PlayerId {
    ids(room)
        .into_iter()
        .find(|p| game(room).role_of(p).is_some_and(|r| r.id == role))
        .expect("verteilt")
}

#[test]
fn liste_nennt_nur_rollen_im_spiel_in_fester_reihenfolge() {
    let mut room = led_by_host(8, 1, &["HEXE", "SEHERIN", "AMOR", "JAEGER", "WEISSER_WERWOLF"]);
    assert_eq!(called(&room), ["AMOR", "SEHERIN", "WERWOLF", "HEXE"]);
    // Amor nur in der ersten Nacht, der Weiße Werwolf jede zweite
    next_night(&mut room);
    assert_eq!(called(&room), ["SEHERIN", "WERWOLF", "WEISSER_WERWOLF", "HEXE"]);
    next_night(&mut room);
    assert_eq!(called(&room), ["SEHERIN", "WERWOLF", "HEXE"]);
}

#[test]
fn das_ganze_rudel_wacht_zusammen_auf() {
    let room = led_by_host(6, 2, &["URWOLF"]);
    let calls = calls(&room, "p1");
    let pack = calls.iter().find(|c| c.role_id == "WERWOLF").expect("Rudel");
    assert_eq!(pack.name, "Die Werwölfe");
    assert_eq!(pack.player_names.len(), 3);
}

#[test]
fn nur_die_spielleitung_sieht_die_liste_und_nur_nachts() {
    let mut room = led_by_host(5, 1, &["SEHERIN"]);
    assert!(calls(&room, "p2").is_empty());
    room.next_phase(&id("p1")).expect("Host");
    assert!(calls(&room, "p1").is_empty());
}

#[test]
fn karten_beim_dieb_in_der_mitte_werden_mit_aufgerufen() {
    let special = ["DIEB", "SEHERIN", "HEXE", "RABE"];
    // Über viele Verteilungen: Jede Rolle steht genau einmal in der Liste, egal wo ihre Karte liegt
    for seed in 0..40 {
        let mut room = room_with(&clock(), &["L", "A", "B", "C", "D", "E"]);
        room.select_game(&id("p1"), GameType::Werwolf).expect("wählbar");
        room.configure_werwolf(&id("p1"), Some(1), Some(&words(&special)), true)
            .expect("Host");
        start(&mut room, seed);
        let middle: Vec<&str> = game(&room).leftover().iter().map(|r| r.id.as_str()).collect();
        let calls = calls(&room, "p1");
        assert_eq!(calls.len(), 5, "Dieb, Seherin, Werwölfe, Hexe, Rabe");
        for call in calls {
            assert_eq!(call.player_names.is_empty(), middle.contains(&call.role_id.as_str()));
            assert!(!call.dead);
        }
    }
}

#[test]
fn tote_sieht_jeder_und_ihre_rolle_steht_als_tot_in_der_liste() {
    let mut room = led_by_host(5, 1, &["SEHERIN"]);
    let seer = holder(&room, "SEHERIN");
    room.set_alive(&id("p1"), &seer, false).expect("Host");
    let view = room.view_for(&id("p2")).expect("Ansicht");
    assert!(view.players.iter().all(|p| p.alive == (p.id != seer)));
    let find = |room: &Room| {
        calls(room, "p1")
            .into_iter()
            .find(|c| c.role_id == "SEHERIN")
            .expect("im Spiel")
    };
    assert!(find(&room).dead);

    room.set_alive(&id("p1"), &seer, true).expect("Host");
    assert!(!find(&room).dead);
}

#[test]
fn nach_der_lobby_leben_alle_wieder() {
    let mut room = led_by_host(5, 1, &[]);
    room.set_alive(&id("p1"), &id("p2"), false).expect("Host");
    room.back_to_lobby(&id("p1")).expect("Host");
    assert!(room.players().all(werwolf::game::Player::alive));
}

#[test]
fn nur_die_spielleitung_hakt_ab_und_nur_mitspieler() {
    let mut room = led_by_host(5, 1, &[]);
    assert_error(room.set_alive(&id("p2"), &id("p3"), false), "error.room.hostOnly");
    assert_error(room.set_alive(&id("p1"), &id("p1"), false), "error.werwolf.noRole");
    room.back_to_lobby(&id("p1")).expect("Host");
    assert_error(room.set_alive(&id("p1"), &id("p2"), false), "error.room.notNow");
}

#[test]
fn aufwachen_ist_in_beiden_sprachen_gleich_geregelt() {
    for night in 1..=4 {
        let ids = |language| -> Vec<&str> {
            roles::waking_up(night, language)
                .iter()
                .map(|(r, _)| r.id.as_str())
                .collect()
        };
        assert_eq!(ids(Language::De), ids(Language::En));
    }
}
