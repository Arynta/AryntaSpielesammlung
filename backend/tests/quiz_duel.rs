mod common;

use std::collections::HashSet;

use common::*;
use werwolf::game::{Game, GameType, Phase, QuizDuelGame, QuizDuelOptions, QuizDuelView, Room, quiz_questions};
use werwolf::i18n::Language;

const MIN: usize = QuizDuelOptions::MIN_QUESTIONS;

/// Anna (`p1`, Host) und Ben spielen die kürzeste Runde aus einer Kategorie.
fn started(category: &str) -> Room {
    let mut room = room_with(&clock(), &["Anna", "Ben"]);
    let host = id("p1");
    room.select_game(&host, GameType::QuizDuel).expect("wählbar");
    room.configure_quiz_duel(&host, i32::try_from(MIN).expect("passt"))
        .expect("Host");
    room.set_quiz_duel_categories(&host, &words(&[category]))
        .expect("gültig");
    start(&mut room, 3);
    room
}

fn game(room: &Room) -> &QuizDuelGame {
    match room.game() {
        Some(Game::QuizDuel(game)) => game,
        other => panic!("kein Quiz-Duell: {other:?}"),
    }
}

fn view(room: &Room, player: &str) -> QuizDuelView {
    room.view_for(&id(player))
        .expect("Ansicht")
        .quiz_duel
        .expect("Quiz-Duell läuft")
}

/// Buchstabe der richtigen bzw. einer falschen Antwort.
fn choice(room: &Room, correct: bool) -> String {
    let answer = &game(room).question(Language::De).answer;
    view(room, "p1")
        .choices
        .into_iter()
        .find(|c| (&c.text == answer) == correct)
        .expect("vorhanden")
        .id
}

#[test]
fn vier_antworten_und_die_richtige_erst_nach_der_aufloesung() {
    let mut room = started("rivers");

    let before = view(&room, "p1");
    assert_eq!(room.phase(), Phase::Guessing);
    assert_eq!(before.choices.len(), 4);
    assert_eq!(before.correct_id, None);
    assert_eq!(before.explanation, None);

    let right = choice(&room, true);
    room.guess_answer(&id("p1"), &right).expect("tippen");
    let waiting = view(&room, "p2");
    assert!(waiting.guesses.is_empty(), "fremde Tipps bleiben geheim");
    assert_eq!(waiting.guessed_ids, [id("p1")]);
    assert_eq!(waiting.correct_id, None);

    let wrong = choice(&room, false);
    room.guess_answer(&id("p2"), &wrong).expect("tippen");
    let revealed = view(&room, "p2");
    assert_eq!(room.phase(), Phase::Reveal);
    assert_eq!(revealed.correct_id, Some(right));
    assert_eq!(
        revealed.explanation.as_ref(),
        Some(&game(&room).question(Language::De).explanation)
    );
    assert_eq!(revealed.guesses.len(), 2);
    assert_eq!((game(&room).score(&id("p1")), game(&room).score(&id("p2"))), (1, 0));
}

#[test]
fn ob_der_tipp_stimmt_zeigt_erst_die_aufloesung() {
    let mut room = started("rivers");
    let gained = |room: &Room| view(room, "p1").scores[0].gained;

    let right = choice(&room, true);
    room.guess_answer(&id("p1"), &right).expect("tippen");
    assert_eq!(gained(&room), 0);
    room.skip_waiting(&id("p1")).expect("auflösen");
    assert_eq!(gained(&room), 1);
}

#[test]
fn tipp_laesst_sich_bis_zur_aufloesung_aendern() {
    let mut room = started("rivers");

    let wrong = choice(&room, false);
    let right = choice(&room, true);
    room.guess_answer(&id("p1"), &wrong).expect("tippen");
    room.guess_answer(&id("p1"), &right).expect("umentscheiden");
    room.skip_waiting(&id("p1")).expect("auflösen");

    assert_eq!(game(&room).score(&id("p1")), 1);
    assert_error(room.guess_answer(&id("p2"), &right), "error.quiz.notGuessing");
}

#[test]
fn spiel_endet_nach_der_letzten_frage_und_laesst_sich_wiederholen() {
    let mut room = started("rivers");

    let mut asked = HashSet::new();
    for number in 1..=MIN {
        asked.insert(game(&room).question(Language::De).question.clone());
        room.skip_waiting(&id("p1")).expect("auflösen");
        if number < MIN {
            room.next_question(&id("p1")).expect("weiter");
        }
    }
    assert_eq!(asked.len(), MIN, "keine Frage doppelt");
    assert_eq!(room.phase(), Phase::Result);
    assert_error(room.next_question(&id("p1")), "error.quiz.notRevealed");

    all_ready(&mut room);
    room.next_round(&id("p1"), &mut rng(4)).expect("noch einmal");
    assert!(
        !asked.contains(&game(&room).question(Language::De).question),
        "erst neue Fragen"
    );
}

#[test]
fn wer_offline_geht_blockiert_die_aufloesung_nicht() {
    let mut room = started("rivers");

    let right = choice(&room, true);
    room.guess_answer(&id("p1"), &right).expect("tippen");
    room.set_connected(&id("p2"), false);

    assert_eq!(room.phase(), Phase::Reveal);
}

#[test]
fn nur_die_spielleitung_loest_auf_und_unbekannte_antworten_gehen_nicht() {
    let mut room = started("rivers");

    assert_error(room.skip_waiting(&id("p2")), "error.room.hostOnly");
    assert_error(room.guess_answer(&id("p2"), "Z"), "error.quiz.unknownAnswer");
}

#[test]
fn fragen_kommen_nur_aus_den_gewaehlten_kategorien() {
    let room = started("space");

    let space = quiz_questions::questions_in(Language::De, &words(&["space"]));
    assert!(space.contains(&game(&room).question(Language::De)));
}

#[test]
fn jeder_sieht_die_frage_in_seiner_sprache_mit_gleichen_buchstaben() {
    let mut room = started("science");
    room.set_language(&id("p2"), Language::En).expect("im Raum");

    for number in 1..=MIN {
        for (player, language) in [("p1", Language::De), ("p2", Language::En)] {
            let question = game(&room).question(language);
            let seen = view(&room, player);
            assert_eq!(seen.question, question.question);
            assert_eq!(seen.choices.len(), 4);
        }
        let (german, english) = (game(&room).question(Language::De), game(&room).question(Language::En));
        let pairs = [(&german.answer, &english.answer)]
            .into_iter()
            .chain(german.wrong.iter().zip(&english.wrong));
        let choices = view(&room, "p1").choices.into_iter().zip(view(&room, "p2").choices);
        let shown: Vec<_> = choices
            .map(|(de, en)| {
                assert_eq!(de.id, en.id);
                (de.text, en.text)
            })
            .collect();
        for (de, en) in pairs {
            assert!(shown.contains(&(de.clone(), en.clone())), "{de} / {en}: {shown:?}");
        }
        room.skip_waiting(&id("p1")).expect("auflösen");
        assert_eq!(view(&room, "p1").correct_id, view(&room, "p2").correct_id);
        assert_eq!(view(&room, "p2").explanation.as_ref(), Some(&english.explanation));
        if number < MIN {
            room.next_question(&id("p1")).expect("weiter");
        }
    }
}

#[test]
fn sprachwechsel_aendert_weder_buchstaben_noch_tipp_noch_punkte() {
    let texts = |view: QuizDuelView| view.choices.into_iter().map(|c| c.text).collect::<Vec<_>>();
    let mut room = started("rivers");
    let right = choice(&room, true);
    room.guess_answer(&id("p1"), &right).expect("tippen");
    let before = view(&room, "p1");

    room.set_language(&id("p1"), Language::En).expect("im Raum");
    let english = view(&room, "p1");
    assert_ne!(english.question, before.question);
    assert_eq!(english.your_guess.as_ref(), Some(&right));

    room.set_language(&id("p1"), Language::De).expect("im Raum");
    assert_eq!(texts(view(&room, "p1")), texts(before));

    room.set_language(&id("p1"), Language::En).expect("im Raum");
    room.skip_waiting(&id("p1")).expect("auflösen");
    assert_eq!(view(&room, "p1").correct_id, Some(right));
    assert_eq!(game(&room).score(&id("p1")), 1);
}

#[test]
fn gestellte_fragen_gelten_in_beiden_sprachen_als_gestellt() {
    let mut room = started("rivers");
    let mut asked = HashSet::new();
    for round in 0..2 {
        for number in 1..=MIN {
            asked.insert(game(&room).question(Language::De).question.clone());
            room.skip_waiting(&id("p1")).expect("auflösen");
            if number < MIN {
                room.next_question(&id("p1")).expect("weiter");
            }
        }
        if round == 0 {
            room.set_language(&id("p1"), Language::En).expect("im Raum");
            all_ready(&mut room);
            room.next_round(&id("p1"), &mut rng(4)).expect("noch einmal");
        }
    }
    assert_eq!(asked.len(), 2 * MIN);
}

/// Zeichen und Zahlen übersetzt man nicht. Bliebe beim Umschalten nur die richtige gleich, wäre sie verraten.
#[test]
fn kurze_antworten_sind_in_beiden_sprachen_gleich() {
    let ids = quiz_questions::category_ids();
    let german = quiz_questions::questions_in(Language::De, &ids);
    let english = quiz_questions::questions_in(Language::En, &ids);
    for (de, en) in german.iter().zip(english) {
        let answers = [(&de.answer, &en.answer)]
            .into_iter()
            .chain(de.wrong.iter().zip(&en.wrong));
        for (a, b) in answers.filter(|(a, _)| a.len() <= 2) {
            assert_eq!(a, b, "{}", de.question);
        }
    }
}

#[test]
fn einstellungen_werden_geprueft() {
    let mut room = room_with(&clock(), &["Anna", "Ben"]);
    let host = id("p1");

    for count in [QuizDuelOptions::MIN_QUESTIONS - 1, QuizDuelOptions::MAX_QUESTIONS + 1] {
        let count = i32::try_from(count).expect("passt");
        assert_error(room.configure_quiz_duel(&host, count), "error.quiz.questionCount");
    }
    assert_error(room.set_quiz_duel_categories(&host, &[]), "error.quiz.noCategory");
    assert_error(
        room.set_quiz_duel_categories(&host, &words(&["unbekannt"])),
        "error.quiz.unknownCategory",
    );
    room.set_quiz_duel_categories(&host, &words(&["space", "rivers"]))
        .expect("gültig");
    let settings = room.view_for(&host).expect("Ansicht").quiz_duel_settings;
    assert_eq!(
        settings.selected_categories,
        ["rivers", "space"],
        "Reihenfolge der Datei"
    );
}

#[test]
fn beide_sprachen_haben_dieselben_kategorien_und_vollstaendige_fragen() {
    for category in quiz_questions::category_ids() {
        let ids = [category];
        let german = quiz_questions::questions_in(Language::De, &ids);
        let english = quiz_questions::questions_in(Language::En, &ids);
        assert!(!german.is_empty(), "{ids:?}");
        assert_eq!(german.len(), english.len(), "{ids:?}");
        for q in german.iter().chain(&english) {
            let answers: HashSet<&String> = q.wrong.iter().chain([&q.answer]).collect();
            assert_eq!(answers.len(), 4, "{}", q.question);
            assert!(answers.iter().all(|a| !a.trim().is_empty()), "{}", q.question);
            assert!(!q.explanation.trim().is_empty(), "{}", q.question);
        }
    }
}
