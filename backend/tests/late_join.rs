//! Beitreten, während schon ein Spiel läuft.

mod common;

use common::*;
use serde_json::Value;
use werwolf::game::{GameType, PlayerId, Room, Spot};

const NAMES: [&str; 5] = ["A", "B", "C", "D", "E"];

/// Laufendes Spiel mit fünf Leuten, danach kommt „Neu“ dazu.
fn joined_late(game: GameType) -> (Room, PlayerId) {
    let mut room = room_with(&clock(), &NAMES);
    room.select_game(&id("p1"), game).expect("wählbar");
    start(&mut room, 3);
    let late = room.add_player("Neu").expect("darf dazukommen").id().clone();
    (room, late)
}

fn view(room: &Room, player: &PlayerId) -> Value {
    serde_json::to_value(room.view_for(player).expect("Ansicht")).expect("JSON")
}

const GAME_VIEWS: [&str; 8] = [
    "werwolf",
    "impostor",
    "tabu",
    "nobodyIsPerfect",
    "quizDuel",
    "punktlandung",
    "buzzer",
    "geoBingo",
];

fn is_marked_waiting(room: &Room, player: &PlayerId) -> bool {
    let view = room.view_for(&id("p1")).expect("Ansicht");
    view.players.iter().any(|p| &p.id == player && p.waiting)
}

#[test]
fn wer_spaeter_kommt_sieht_nichts_vom_laufenden_spiel() {
    for game in [
        GameType::Werwolf,
        GameType::Impostor,
        GameType::Doppelgaenger,
        GameType::Tabu,
        GameType::NobodyIsPerfect,
        GameType::QuizDuel,
        GameType::Punktlandung,
    ] {
        let (room, late) = joined_late(game);
        let view = view(&room, &late);
        for key in GAME_VIEWS {
            assert!(view[key].is_null(), "{game:?} zeigt {key}");
        }
        assert!(is_marked_waiting(&room, &late), "{game:?}");
        assert!(!is_marked_waiting(&room, &id("p2")), "{game:?}");
    }
}

#[test]
fn auch_die_impostor_aufloesung_bleibt_verborgen_und_ab_der_naechsten_runde_spielt_man_mit() {
    let (mut room, late) = joined_late(GameType::Impostor);
    room.start_voting(&id("p1")).expect("Host");
    assert_error(room.start_voting(&id("p1")), "error.impostor.votingStarted");
    assert_error(room.vote(&late, &id("p1")), "error.notInRound");
    assert_error(room.vote(&id("p1"), &late), "error.impostor.unknownTarget");
    for (voter, target) in [("p1", "p2"), ("p2", "p1"), ("p3", "p1"), ("p4", "p1"), ("p5", "p1")] {
        room.vote(&id(voter), &id(target)).expect("Stimme");
    }
    assert!(
        view(&room, &id("p2"))["impostor"]["result"].is_object(),
        "auf den Neuen wartet niemand"
    );
    assert!(view(&room, &late)["impostor"].is_null());

    all_ready(&mut room);
    room.next_round(&id("p1"), &mut rng(8)).expect("Host");
    assert!(view(&room, &late)["impostor"].is_object());
    assert!(!is_marked_waiting(&room, &late));
}

#[test]
fn wer_wartet_kann_nicht_mitspielen() {
    let (mut quiz, late) = joined_late(GameType::QuizDuel);
    assert_error(quiz.guess_answer(&late, "A"), "error.notInRound");

    let (mut nobody, late) = joined_late(GameType::NobodyIsPerfect);
    assert_error(nobody.submit_answer(&late, "Lüge"), "error.notInRound");

    let (mut punktlandung, late) = joined_late(GameType::Punktlandung);
    assert_error(punktlandung.submit_clue(&late, "Kaffee"), "error.notInRound");

    let (mut geo, late) = joined_late(GameType::GeoBingo);
    let spot = Spot::new("123456", 0.5, 0.5, 0.0).expect("gültig");
    assert_error(geo.claim_geo_bingo_field(&late, 0, spot), "error.notInRound");
}

#[test]
fn beim_buzzer_ist_man_sofort_dabei() {
    let (mut room, late) = joined_late(GameType::Buzzer);
    assert!(!is_marked_waiting(&room, &late));
    room.press_buzzer(&late).expect("darf drücken");
    room.judge_buzzer(&id("p1"), &late, true).expect("Host");
    let scores = room.view_for(&late).expect("Ansicht").buzzer.expect("läuft").scores;
    assert!(scores.iter().any(|s| s.player_id == late && s.score == 1));
}

#[test]
fn die_spielleitung_wartet_nie() {
    let (room, _) = joined_late(GameType::Buzzer);
    assert!(!is_marked_waiting(&room, &id("p1")));
}

#[test]
fn bei_werwolf_wartet_man_bis_zur_lobby() {
    let (mut room, late) = joined_late(GameType::Werwolf);
    assert_error(room.set_ready(&late, true), "error.room.roundRunning");
    assert_error(room.set_alive(&id("p1"), &late, false), "error.werwolf.noRole");
    room.back_to_lobby(&id("p1")).expect("Host");
    start(&mut room, 6);
    assert!(view(&room, &late)["werwolf"].is_object());
}

#[test]
fn wartende_verlassen_den_raum_ganz_und_geben_ihren_platz_frei() {
    let (mut room, late) = joined_late(GameType::Impostor);
    room.leave(&late).expect("darf gehen");
    assert_eq!(room.players().len(), NAMES.len());
    room.add_player("Neu").expect("Name wieder frei");
}

#[test]
fn spielerlimit_und_namen_gelten_auch_im_laufenden_spiel() {
    let mut room = room_with(&clock(), &NAMES);
    room.set_player_limit(&id("p1"), 6).expect("Host");
    room.select_game(&id("p1"), GameType::Impostor).expect("wählbar");
    start(&mut room, 3);
    assert_error(room.add_player("a"), "error.name.taken");
    room.add_player("F").expect("passt");
    assert_error(room.add_player("G"), "error.room.full");
}

#[test]
fn bei_tabu_mit_gewaehlten_teams_kommt_man_ins_kleinste() {
    let mut room = room_with(&clock(), &NAMES);
    room.select_game(&id("p1"), GameType::Tabu).expect("wählbar");
    room.configure_tabu(&id("p1"), 60, false, 2, 10).expect("Host");
    for (player, team) in [("p1", 0), ("p2", 1), ("p3", 0), ("p4", 1), ("p5", 0)] {
        room.choose_team(&id(player), None, team).expect("Lobby");
    }
    start(&mut room, 3);
    let late = room.add_player("Neu").expect("darf dazukommen").id().clone();
    let teams = room.view_for(&late).expect("Ansicht").tabu_settings.teams;
    assert!(teams[1].contains(&late));
}
