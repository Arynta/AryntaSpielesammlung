//! Die Spielleitung geht oder verliert die Verbindung, ein anderer übernimmt.

mod common;

use std::sync::Arc;

use common::*;
use werwolf::clock::ManualClock;
use werwolf::game::{GameType, Phase, Room};

const NAMES: [&str; 5] = ["A", "B", "C", "D", "E"];
const LED_BY_NOBODY: [GameType; 7] = [
    GameType::Werwolf,
    GameType::Impostor,
    GameType::Doppelgaenger,
    GameType::Tabu,
    GameType::NobodyIsPerfect,
    GameType::QuizDuel,
    GameType::Punktlandung,
];

fn running(clock: &Arc<ManualClock>, game: GameType) -> Room {
    let mut room = room_with(clock, &NAMES);
    room.select_game(&id("p1"), game).expect("wählbar");
    start(&mut room, 3);
    room
}

fn custom_word_set(room: &Room) -> bool {
    let view = room.view_for(&id("p2")).expect("Ansicht");
    view.impostor_settings.custom_word_set
}

#[test]
fn geht_der_host_mitten_im_spiel_uebernimmt_der_naechste_und_die_runde_laeuft_weiter() {
    for game in LED_BY_NOBODY {
        let mut room = running(&clock(), game);
        let phase = room.phase();
        room.leave(&id("p1")).expect("im Raum");
        assert_eq!(room.host_id(), Some(&id("p2")), "{game:?}");
        assert_eq!(room.phase(), phase, "{game:?}");
        room.back_to_lobby(&id("p2")).expect("neuer Host");
    }
}

#[test]
fn wer_offline_ist_wird_nicht_host() {
    let mut playing = running(&clock(), GameType::QuizDuel);
    let mut lobby = room_with(&clock(), &NAMES);
    for room in [&mut playing, &mut lobby] {
        room.set_connected(&id("p2"), false);
        room.leave(&id("p1")).expect("im Raum");
        assert_eq!(room.host_id(), Some(&id("p3")));
    }
}

#[test]
fn ohne_netz_wechselt_der_host_erst_nach_zwei_minuten_und_bekommt_die_leitung_nicht_zurueck() {
    let clock = clock();
    let mut playing = running(&clock, GameType::QuizDuel);
    let mut lobby = room_with(&clock, &NAMES);
    for room in [&mut playing, &mut lobby] {
        room.set_connected(&id("p1"), false);
        clock.advance(seconds(119));
        assert!(!room.expire_absences());
        assert_eq!(room.host_id(), Some(&id("p1")));
        clock.advance(seconds(1));
        assert!(room.expire_absences());
        assert_eq!(room.host_id(), Some(&id("p2")));
        room.set_connected(&id("p1"), true);
        assert_eq!(room.host_id(), Some(&id("p2")));
    }
}

#[test]
fn kommt_der_host_rechtzeitig_zurueck_bleibt_er_host() {
    let clock = clock();
    let mut room = running(&clock, GameType::QuizDuel);
    room.set_connected(&id("p1"), false);
    clock.advance(seconds(60));
    room.set_connected(&id("p1"), true);
    clock.advance(seconds(60));
    assert!(!room.expire_absences());
    assert_eq!(room.host_id(), Some(&id("p1")));
}

#[test]
fn sind_alle_offline_uebernimmt_wer_nach_den_zwei_minuten_zuerst_da_ist() {
    let clock = clock();
    let mut room = room_with(&clock, &["A", "B"]);
    room.set_connected(&id("p1"), false);
    room.set_connected(&id("p2"), false);
    clock.advance(seconds(120));
    assert!(!room.expire_absences());
    assert_eq!(room.absence_ends_at(), None, "sonst käme der Weckruf endlos wieder");
    room.set_connected(&id("p2"), true);
    assert_eq!(room.host_id(), Some(&id("p2")));

    room.set_connected(&id("p2"), false);
    clock.advance(seconds(120));
    let late = room.add_player("C").expect("Platz frei").id().clone();
    assert_eq!(room.host_id(), Some(&late));
}

#[test]
fn leitet_der_host_nur_geht_es_zurueck_in_die_lobby() {
    let leave_as_leader = |game: GameType, prepare: fn(&mut Room)| {
        let mut room = room_with(&clock(), &NAMES);
        room.select_game(&id("p1"), game).expect("wählbar");
        prepare(&mut room);
        start(&mut room, 3);
        room.leave(&id("p1")).expect("im Raum");
        assert_eq!(room.host_id(), Some(&id("p2")), "{game:?}");
        assert_eq!(room.phase(), Phase::Lobby, "{game:?}");
        assert!(!custom_word_set(&room), "{game:?}");
        assert_eq!(room.players().len(), 4, "{game:?}");
    };
    leave_as_leader(GameType::Buzzer, |_| {});
    leave_as_leader(GameType::Werwolf, |room| {
        room.configure_werwolf(&id("p1"), Some(1), Some(&[]), true)
            .expect("Host");
    });
    leave_as_leader(GameType::Impostor, |room| {
        room.configure_impostor(&id("p1"), true, "Leuchtturm", "")
            .expect("Host");
    });
    leave_as_leader(GameType::Doppelgaenger, |room| {
        room.configure_impostor(&id("p1"), true, "Tee", "Kaffee").expect("Host");
    });
}

/// Als Host würde ein Wartender nicht mehr warten und sähe das geheime Wort.
#[test]
fn sind_nur_noch_wartende_da_geht_es_zurueck_in_die_lobby() {
    let mut room = running(&clock(), GameType::Impostor);
    let late = room.add_player("Neu").expect("darf dazukommen").id().clone();
    for player in ["p2", "p3", "p4", "p5", "p1"] {
        room.leave(&id(player)).expect("im Raum");
    }
    assert_eq!(room.host_id(), Some(&late));
    assert_eq!(room.phase(), Phase::Lobby);
}
