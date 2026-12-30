mod common;

use std::collections::HashSet;

use common::*;
use werwolf::game::{
    Game, GameType, Phase, PlayerId, PunktlandungGame, PunktlandungOptions, PunktlandungView, Room, opposite_pairs,
};
use werwolf::i18n::Language;

const THREE: [&str; 3] = ["Anna", "Ben", "Cem"];

fn started(names: &[&str], clues_per_player: i32) -> Room {
    let mut room = room_with(&clock(), names);
    room.select_game(&id("p1"), GameType::Punktlandung).expect("wählbar");
    room.configure_punktlandung(&id("p1"), clues_per_player).expect("Host");
    start(&mut room, 3);
    room
}

fn game(room: &Room) -> &PunktlandungGame {
    match room.game() {
        Some(Game::Punktlandung(game)) => game,
        other => panic!("keine Punktlandung: {other:?}"),
    }
}

fn view(room: &Room, player: &PlayerId) -> PunktlandungView {
    room.view_for(player).expect("Ansicht").punktlandung.expect("läuft")
}

fn giver(room: &Room) -> PlayerId {
    game(room).clue_giver().clone()
}

fn guessers(room: &Room) -> Vec<PlayerId> {
    ids(room).into_iter().filter(|player| *player != giver(room)).collect()
}

fn give_clue(room: &mut Room) {
    let giver = giver(room);
    room.submit_clue(&giver, "Kaffee").expect("gültiger Hinweis");
}

/// Eine Stelle mit genau diesem Abstand zum Ziel, auf der Seite, auf der Platz ist.
fn away_from_target(room: &Room, distance: i32) -> i32 {
    let target = i32::try_from(game(room).target()).expect("passt");
    if target >= distance {
        target - distance
    } else {
        target + distance
    }
}

/// Hinweis geben, dann tippt jeder im genannten Abstand zum Ziel.
fn play_round(room: &mut Room, distances: &[i32]) {
    give_clue(room);
    for (player, distance) in guessers(room).iter().zip(distances) {
        let position = away_from_target(room, *distance);
        room.tip_position(player, position).expect("gültiger Tipp");
    }
}

#[test]
fn nur_der_hinweisgeber_kennt_das_ziel_vor_der_aufloesung() {
    let mut room = started(&THREE, 2);
    assert_eq!(room.phase(), Phase::Writing);
    let giver = giver(&room);
    let target = game(&room).target();
    for expected in [Phase::Writing, Phase::Guessing] {
        assert_eq!(room.phase(), expected);
        assert_eq!(view(&room, &giver).target, Some(target));
        for player in guessers(&room) {
            assert_eq!(view(&room, &player).target, None);
        }
        if expected == Phase::Writing {
            give_clue(&mut room);
        }
    }
    let first = guessers(&room)[0].clone();
    room.tip_position(&first, 42).expect("gültiger Tipp");
    let waiting = view(&room, &guessers(&room)[1]);
    assert_eq!(waiting.tipped_ids, std::slice::from_ref(&first));
    assert!(waiting.tips.is_empty(), "Wohin getippt wurde, bleibt geheim");
    assert_eq!(waiting.your_tip, None);
    assert_eq!(view(&room, &first).your_tip, Some(42));
}

#[test]
fn nach_der_aufloesung_sehen_alle_ziel_und_zeiger() {
    let mut room = started(&THREE, 2);
    play_round(&mut room, &[0, 20]);
    assert_eq!(room.phase(), Phase::Reveal);
    for player in ids(&room) {
        let view = view(&room, &player);
        assert_eq!(view.target, Some(game(&room).target()));
        assert_eq!(view.tips.len(), 2);
        assert_eq!(view.clue.as_deref(), Some("Kaffee"));
    }
}

#[test]
fn punkte_nach_abstand() {
    for (distance, points) in [(0, 4), (3, 4), (4, 3), (9, 3), (10, 2), (15, 2), (16, 0), (50, 0)] {
        let mut room = started(&THREE, 1);
        play_round(&mut room, &[distance, distance]);
        for player in ids(&room) {
            assert_eq!(game(&room).score(&player), points, "Abstand {distance}");
        }
    }
}

#[test]
fn hinweisgeber_bekommt_den_gerundeten_durchschnitt() {
    // 4 und 3 Punkte sind im Schnitt 3,5, also 4. Bei 4, 0 und 0 bleibt 1.
    for (names, distances, average) in [
        (&["A", "B", "C"][..], &[0, 9][..], 4),
        (&["A", "B", "C", "D"][..], &[0, 50, 50][..], 1),
    ] {
        let mut room = started(names, 2);
        play_round(&mut room, distances);
        assert_eq!(game(&room).score(&giver(&room)), average);
    }
}

#[test]
fn tipp_laesst_sich_aendern_bis_alle_fertig_sind() {
    let mut room = started(&THREE, 1);
    give_clue(&mut room);
    let players = guessers(&room);
    room.tip_position(&players[0], 10).expect("Tipp");
    room.tip_position(&players[0], 90).expect("geändert");
    room.tip_position(&players[1], 50).expect("Tipp");
    assert_eq!(room.phase(), Phase::Reveal);
    assert_eq!(view(&room, &players[1]).tips[0].position, 90);
    assert_error(room.tip_position(&players[0], 5), "error.punktlandung.notGuessing");
}

#[test]
fn hinweis_wird_bereinigt_und_geprueft() {
    let mut room = started(&THREE, 2);
    let giver = giver(&room);
    let other = guessers(&room)[0].clone();
    assert_error(room.submit_clue(&other, "Tee"), "error.punktlandung.notYourClue");
    assert_error(room.submit_clue(&giver, " \u{200B} "), "error.punktlandung.emptyClue");
    let longest = "x".repeat(PunktlandungOptions::MAX_CLUE_LENGTH);
    assert_error(
        room.submit_clue(&giver, &format!("{longest}x")),
        "error.punktlandung.clueTooLong",
    );
    assert_error(room.tip_position(&other, 50), "error.punktlandung.notGuessing");
    room.submit_clue(&giver, "  Heißer   Tee ").expect("gültig");
    assert_eq!(view(&room, &other).clue.as_deref(), Some("Heißer Tee"));
    assert_error(room.submit_clue(&giver, "Doch Kaffee"), "error.punktlandung.notWriting");
}

#[test]
fn tipp_nur_auf_der_skala_und_nicht_vom_hinweisgeber() {
    let mut room = started(&THREE, 2);
    give_clue(&mut room);
    let player = guessers(&room)[0].clone();
    for outside in [-1, 101, i32::MIN, i32::MAX] {
        assert_error(
            room.tip_position(&player, outside),
            "error.punktlandung.unknownPosition",
        );
    }
    let giver = giver(&room);
    assert_error(room.tip_position(&giver, 50), "error.punktlandung.ownClue");
    room.tip_position(&player, 0).expect("ganz links");
    room.tip_position(&player, 100).expect("ganz rechts");
}

#[test]
fn jeder_gibt_gleich_viele_hinweise_dann_ist_schluss() {
    let mut room = started(&THREE, 2);
    let mut givers = Vec::new();
    let mut pairs = HashSet::new();
    for number in 1..=6 {
        assert_eq!(room.round(), number);
        givers.push(giver(&room));
        pairs.insert(view(&room, &id("p1")).left);
        play_round(&mut room, &[0, 0]);
        if number < 6 {
            assert_eq!(room.phase(), Phase::Reveal);
            assert_error(room.next_question(&id("p2")), "error.room.hostOnly");
            room.next_question(&id("p1")).expect("Host");
        }
    }
    assert_eq!(room.phase(), Phase::Result);
    assert_eq!(pairs.len(), 6, "kein Paar doppelt");
    for player in ids(&room) {
        assert_eq!(givers.iter().filter(|g| **g == player).count(), 2);
        assert_eq!(game(&room).score(&player), 24);
    }

    all_ready(&mut room);
    room.next_round(&id("p1"), &mut rng(9)).expect("neues Spiel");
    assert_eq!(room.phase(), Phase::Writing);
    assert_eq!(game(&room).score(&id("p1")), 0);
    assert!(!pairs.contains(&view(&room, &id("p1")).left), "neue Gegensätze");
}

#[test]
fn neue_runde_startet_ohne_reste() {
    let mut room = started(&THREE, 2);
    play_round(&mut room, &[0, 0]);
    room.next_question(&id("p1")).expect("Host");
    let view = view(&room, &guessers(&room)[0]);
    assert_eq!(view.clue, None);
    assert_eq!(view.target, None);
    assert_eq!(view.your_tip, None);
    assert!(view.tipped_ids.is_empty());
    assert!(view.scores.iter().all(|s| s.gained == 0 && s.score == 4));
}

#[test]
fn auf_offline_spieler_wird_beim_tippen_nicht_gewartet() {
    let mut room = started(&THREE, 2);
    give_clue(&mut room);
    let players = guessers(&room);
    room.set_connected(&players[1], false);
    assert_eq!(
        room.phase(),
        Phase::Guessing,
        "ohne einen Tipp gibt es nichts aufzulösen"
    );
    room.set_connected(&players[1], true);
    room.tip_position(&players[0], 50).expect("Tipp");
    assert_eq!(room.phase(), Phase::Guessing);
    room.set_connected(&players[1], false);
    assert_eq!(room.phase(), Phase::Reveal);
}

#[test]
fn ohne_hinweis_kann_der_host_die_runde_ueberspringen() {
    let mut room = started(&THREE, 1);
    assert_error(room.skip_waiting(&id("p2")), "error.room.hostOnly");
    let first = giver(&room);
    room.set_connected(&first, false);
    assert_eq!(room.phase(), Phase::Writing, "vielleicht kommt er gleich zurück");
    let host = room.host_id().expect("Host").clone();
    room.skip_waiting(&host).expect("Host");
    assert_eq!(room.phase(), Phase::Writing);
    assert_eq!(room.round(), 2);
    assert_ne!(giver(&room), first);
    room.skip_waiting(&host).expect("Host");
    room.skip_waiting(&host).expect("Host");
    assert_eq!(room.phase(), Phase::Result, "nach der letzten Runde ist Schluss");
    assert_error(room.skip_waiting(&host), "error.punktlandung.nobodyToWaitFor");
}

#[test]
fn host_loest_ohne_die_fehlenden_tipps_auf() {
    let mut room = started(&THREE, 2);
    give_clue(&mut room);
    let player = guessers(&room)[0].clone();
    let position = away_from_target(&room, 0);
    room.tip_position(&player, position).expect("Tipp");
    room.skip_waiting(&id("p1")).expect("Host");
    assert_eq!(room.phase(), Phase::Reveal);
    assert_eq!(game(&room).score(&player), 4);
    assert_eq!(game(&room).score(&giver(&room)), 4, "es zählt nur, wer getippt hat");
}

#[test]
fn anzahl_der_hinweise_wird_geprueft() {
    let mut room = room_with(&clock(), &THREE);
    for wrong in [-1, 0, 4] {
        assert_error(
            room.configure_punktlandung(&id("p1"), wrong),
            "error.punktlandung.clueCount",
        );
    }
    assert_error(room.configure_punktlandung(&id("p2"), 1), "error.room.hostOnly");
    let settings = room.view_for(&id("p2")).expect("Ansicht").punktlandung_settings;
    assert_eq!(settings.clues_per_player, 2);
}

#[test]
fn gegensaetze_sind_in_beiden_sprachen_brauchbar() {
    let german = opposite_pairs::all(Language::De);
    let english = opposite_pairs::all(Language::En);
    assert_eq!(german.len(), english.len());
    for pairs in [german, english] {
        let lefts: HashSet<&str> = pairs.iter().map(|p| p.left.as_str()).collect();
        assert_eq!(lefts.len(), pairs.len(), "jedes linke Ende gibt es nur einmal");
        for pair in pairs {
            assert!(!pair.left.trim().is_empty() && !pair.right.trim().is_empty());
            assert_ne!(pair.left, pair.right);
        }
    }
    // Das größte Spiel kommt ohne Wiederholung aus
    assert!(german.len() >= werwolf::game::MAX_PLAYERS * PunktlandungOptions::MAX_CLUES);
}

#[test]
fn zu_zweit_punktet_nur_wer_raet() {
    let mut room = started(&["Anna", "Ben"], 1);
    let first = giver(&room);
    let second = guessers(&room)[0].clone();
    play_round(&mut room, &[0]);
    assert_eq!(room.phase(), Phase::Reveal);
    assert_eq!(game(&room).score(&second), 4);
    assert_eq!(game(&room).score(&first), 0, "sonst wäre jedes Spiel unentschieden");
    room.next_question(&id("p1")).expect("Host");
    assert_eq!(giver(&room), second);
    play_round(&mut room, &[9]);
    assert_eq!(room.phase(), Phase::Result);
    assert_eq!(game(&room).score(&second), 4);
    assert_eq!(game(&room).score(&first), 3);
}
