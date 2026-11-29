mod common;

use std::collections::HashSet;

use common::*;
use werwolf::game::{
    Game, GameType, NobodyIsPerfectGame, NobodyIsPerfectOptions, NobodyIsPerfectView, Phase, Room, questions,
};
use werwolf::i18n::Language;

const THREE: [&str; 3] = ["Anna", "Ben", "Cem"];

fn started(question_count: i32) -> Room {
    let mut room = room_with(&clock(), &THREE);
    room.select_game(&id("p1"), GameType::NobodyIsPerfect).expect("wählbar");
    room.configure_nobody_is_perfect(&id("p1"), question_count)
        .expect("Host");
    start(&mut room, 3);
    room
}

fn game(room: &Room) -> &NobodyIsPerfectGame {
    match room.game() {
        Some(Game::NobodyIsPerfect(game)) => game,
        other => panic!("kein Nobody is Perfect: {other:?}"),
    }
}

fn choice_of(room: &Room, author: Option<&str>) -> String {
    let author = author.map(id);
    game(room)
        .choices()
        .iter()
        .find(|c| c.author == author)
        .expect("Antwort vorhanden")
        .id
        .clone()
}

fn truth(room: &Room) -> String {
    choice_of(room, None)
}

fn view(room: &Room, player: &str) -> NobodyIsPerfectView {
    room.view_for(&id(player))
        .expect("Ansicht")
        .nobody_is_perfect
        .expect("läuft")
}

fn answer(room: &mut Room, player: &str, text: &str) {
    room.submit_answer(&id(player), text).expect("gültige Antwort");
}

fn guess(room: &mut Room, player: &str, choice: &str) {
    room.guess_answer(&id(player), choice).expect("gültiger Tipp");
}

/// p1, p2 und p3 schreiben je eine Antwort.
fn all_write(room: &mut Room) {
    answer(room, "p1", "Lüge von Anna");
    answer(room, "p2", "Lüge von Ben");
    answer(room, "p3", "Lüge von Cem");
}

#[test]
fn startet_mit_der_ersten_frage() {
    let room = started(5);
    assert_eq!(room.phase(), Phase::Writing);
    assert_eq!(room.round(), 1);
    let view = view(&room, "p1");
    assert_eq!(view.question_count, 5);
    assert!(!view.question.is_empty());
    assert_eq!(view.answer, None, "Die echte Antwort bleibt bis zur Auflösung geheim");
    assert!(view.choices.is_empty());
}

#[test]
fn geht_zum_tippen_wenn_alle_geschrieben_haben() {
    let mut room = started(5);
    answer(&mut room, "p1", "Lüge von Anna");
    answer(&mut room, "p2", "Lüge von Ben");
    assert_eq!(room.phase(), Phase::Writing);
    assert_eq!(view(&room, "p3").answered_ids, [id("p1"), id("p2")]);
    answer(&mut room, "p3", "Lüge von Cem");
    assert_eq!(room.phase(), Phase::Guessing);
    let view = view(&room, "p1");
    let letters: Vec<&str> = view.choices.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(letters, ["A", "B", "C", "D"]);
    assert!(view.choices.iter().any(|c| c.text == game(&room).question().answer));
    assert_eq!(view.your_choice_id, Some(choice_of(&room, Some("p1"))));
    assert_eq!(view.answer, None);
}

#[test]
fn antwort_wird_bereinigt_und_geprueft() {
    let mut room = started(5);
    assert_error(room.submit_answer(&id("p1"), "   "), "error.nip.emptyAnswer");
    let too_long = "x".repeat(NobodyIsPerfectOptions::MAX_ANSWER_LENGTH + 1);
    assert_error(room.submit_answer(&id("p1"), &too_long), "error.nip.answerTooLong");
    answer(&mut room, "p1", "  Eine   Lüge \u{200B} ");
    assert_eq!(view(&room, "p1").your_answer.as_deref(), Some("Eine Lüge"));
    answer(&mut room, "p1", "Doch was anderes");
    assert_eq!(view(&room, "p1").your_answer.as_deref(), Some("Doch was anderes"));
}

#[test]
fn auf_die_eigene_antwort_darf_man_nicht_tippen() {
    let mut room = started(5);
    all_write(&mut room);
    let own = choice_of(&room, Some("p1"));
    assert_error(room.guess_answer(&id("p1"), &own), "error.nip.ownAnswer");
    assert_error(room.guess_answer(&id("p1"), "Z"), "error.nip.unknownAnswer");
}

#[test]
fn punkte_fuer_richtige_tipps_und_gelungene_taeuschungen() {
    let mut room = started(5);
    all_write(&mut room);
    let (real, annas) = (truth(&room), choice_of(&room, Some("p1")));
    guess(&mut room, "p1", &real); // Anna liegt richtig: +1 Anna
    guess(&mut room, "p2", &annas); // Ben fällt auf Anna rein: +1 Anna
    guess(&mut room, "p3", &annas); // Cem auch: +1 Anna
    assert_eq!(room.phase(), Phase::Reveal);
    assert_eq!(game(&room).score(&id("p1")), 3);
    assert_eq!(game(&room).score(&id("p2")), 0);
    assert_eq!(game(&room).score(&id("p3")), 0);
    let view = view(&room, "p2");
    assert_eq!(view.answer.as_ref(), Some(&game(&room).question().answer));
    let lie = view
        .reveal
        .iter()
        .find(|r| r.author_id == Some(id("p1")))
        .expect("Annas");
    assert_eq!(lie.guesser_ids, [id("p2"), id("p3")]);
    let real = view.reveal.iter().find(|r| r.correct).expect("echte");
    assert_eq!(real.author_id, None);
    assert_eq!(real.guesser_ids, [id("p1")]);
    assert_eq!(view.scores[0].gained, 3);
}

#[test]
fn naechste_frage_und_spielende() {
    let mut room = started(3);
    let mut asked = HashSet::new();
    for number in 1..=3 {
        assert_eq!(room.round(), number);
        asked.insert(game(&room).question().question.clone());
        all_write(&mut room);
        let real = truth(&room);
        for player in ids(&room) {
            room.guess_answer(&player, &real).expect("richtig tippen");
        }
        if number < 3 {
            assert_eq!(room.phase(), Phase::Reveal);
            assert_error(room.next_question(&id("p2")), "error.room.hostOnly");
            room.next_question(&id("p1")).expect("Host");
            assert_eq!(view(&room, "p1").your_answer, None);
        }
    }
    assert_eq!(room.phase(), Phase::Result);
    assert_eq!(asked.len(), 3, "Keine Frage doppelt");
    assert_eq!(game(&room).score(&id("p1")), 3);
    assert_error(room.next_question(&id("p1")), "error.nip.notRevealed");
    all_ready(&mut room);
    room.next_round(&id("p1"), &mut rng(4)).expect("neues Spiel");
    assert_eq!(room.phase(), Phase::Writing);
    assert_eq!(game(&room).score(&id("p1")), 0);
    assert!(
        !asked.contains(&game(&room).question().question),
        "Neues Spiel, neue Fragen"
    );
}

#[test]
fn offline_spieler_halten_nicht_auf() {
    let mut room = started(5);
    answer(&mut room, "p1", "Lüge von Anna");
    answer(&mut room, "p2", "Lüge von Ben");
    room.set_connected(&id("p3"), false);
    assert_eq!(room.phase(), Phase::Guessing);
    assert_eq!(game(&room).choices().len(), 3);
    let real = truth(&room);
    guess(&mut room, "p1", &real);
    room.set_connected(&id("p3"), true);
    guess(&mut room, "p2", &real);
    assert_eq!(room.phase(), Phase::Guessing, "Cem ist wieder da und darf noch tippen");
    let annas = choice_of(&room, Some("p1"));
    guess(&mut room, "p3", &annas);
    assert_eq!(room.phase(), Phase::Reveal);
}

#[test]
fn spielleitung_kann_nicht_laenger_warten() {
    let mut room = started(5);
    // Ohne eine einzige Antwort geht es nicht weiter
    assert_error(room.skip_waiting(&id("p1")), "error.nip.noAnswers");
    answer(&mut room, "p2", "Lüge von Ben");
    assert_error(room.skip_waiting(&id("p2")), "error.room.hostOnly");
    room.skip_waiting(&id("p1")).expect("Host");
    assert_eq!(room.phase(), Phase::Guessing);
    let bens = choice_of(&room, Some("p2"));
    guess(&mut room, "p1", &bens);
    room.skip_waiting(&id("p1")).expect("Host");
    assert_eq!(room.phase(), Phase::Reveal);
    assert_eq!(game(&room).score(&id("p2")), 1);
}

#[test]
fn erfinder_bleiben_bis_zur_aufloesung_geheim() {
    let mut room = started(5);
    all_write(&mut room);
    let view = view(&room, "p2");
    assert!(view.reveal.is_empty());
    assert_eq!(view.answer, None);
}

#[test]
fn fragenzahl_nur_in_grenzen() {
    let mut room = room_with(&clock(), &["Anna"]);
    let host = id("p1");
    let min = i32::try_from(NobodyIsPerfectOptions::MIN_QUESTIONS).expect("passt");
    let max = i32::try_from(NobodyIsPerfectOptions::MAX_QUESTIONS).expect("passt");
    for count in [min - 1, max + 1] {
        assert_error(
            room.configure_nobody_is_perfect(&host, count),
            "error.nip.questionCount",
        );
    }
    room.configure_nobody_is_perfect(&host, 12).expect("gültig");
    let settings = room.view_for(&host).expect("Ansicht").nobody_is_perfect_settings;
    assert_eq!(settings.question_count, 12);
}

#[test]
fn fragen_sind_vollstaendig() {
    for language in Language::ALL {
        let all = questions::all(language);
        assert!(all.len() >= 60);
        let unique: HashSet<&str> = all.iter().map(|q| q.question.as_str()).collect();
        assert_eq!(unique.len(), all.len(), "Keine doppelten Fragen");
        for q in all {
            assert!(!q.question.trim().is_empty());
            assert!(!q.answer.trim().is_empty(), "{}", q.question);
            let length = q.answer.encode_utf16().count();
            assert!(length <= NobodyIsPerfectOptions::MAX_ANSWER_LENGTH, "{}", q.question);
        }
    }
}
