mod common;

use std::collections::HashSet;

use common::*;
use werwolf::game::{Game, GameType, ImpostorGame, Part, Phase, PlayerId, Room, impostor_words};
use werwolf::i18n::Language;

fn lobby(names: &[&str]) -> Room {
    let mut room = common::room_with(&clock(), names);
    room.select_game(&id("p1"), GameType::Impostor2).expect("wählbar");
    room
}

fn started(names: &[&str], seed: u64) -> Room {
    let mut room = lobby(names);
    start(&mut room, seed);
    room
}

fn game(room: &Room) -> &ImpostorGame {
    match room.game() {
        Some(Game::Impostor(game)) => game,
        other => panic!("kein Impostor2: {other:?}"),
    }
}

fn impostor_of(room: &Room) -> PlayerId {
    let impostors = game(room).impostors();
    assert_eq!(impostors.len(), 1);
    impostors[0].clone()
}

fn view(room: &Room, player: &PlayerId) -> werwolf::game::ImpostorView {
    room.view_for(player)
        .expect("Ansicht")
        .impostor
        .expect("Impostor2 läuft")
}

fn finish_voting(room: &mut Room) {
    room.start_voting(&id("p1")).expect("Host");
    let impostor = impostor_of(room);
    let other = ids(room).into_iter().find(|p| *p != impostor).expect("Crew");
    for player in ids(room) {
        let target = if player == impostor { &other } else { &impostor };
        room.vote(&player, target).expect("gültige Stimme");
    }
}

#[test]
fn impostor_bekommt_das_andere_wort_und_haelt_sich_fuer_crew() {
    let room = started(&["A", "B", "C", "D"], 3);
    let secret = game(&room).secret().clone();
    let impostor_word = secret.impostor_word.clone().expect("Wortpaar");
    assert_ne!(secret.word, impostor_word);
    let impostor = impostor_of(&room);
    for player in ids(&room) {
        let view = view(&room, &player);
        assert_eq!(view.part, Part::Crew, "Niemand darf vorher wissen, wer Impostor ist");
        assert!(view.fellow_impostors.is_empty());
        assert_eq!(view.category, secret.category);
        let expected = if player == impostor {
            &impostor_word
        } else {
            &secret.word
        };
        assert_eq!(view.word.as_ref(), Some(expected));
    }
}

#[test]
fn aufloesung_zeigt_beide_woerter() {
    let mut room = started(&["A", "B", "C"], 4);
    finish_voting(&mut room);
    assert_eq!(room.phase(), Phase::Result);
    let secret = game(&room).secret().clone();
    let result = view(&room, &id("p1")).result.expect("Ergebnis");
    assert_eq!(result.word, secret.word);
    assert_eq!(result.impostor_word, secret.impostor_word);
    assert!(result.impostor_caught);
}

#[test]
fn startspieler_kann_auch_ein_impostor_sein() {
    let impostor_started = (0..40).any(|seed| {
        let room = started(&["A", "B", "C"], seed);
        game(&room).start_player() == Some(&impostor_of(&room))
    });
    assert!(impostor_started, "Wer anfängt, darf nicht wissen, dass er Crew ist");
}

#[test]
fn minecraft_hat_wortpaare() {
    let mut room = lobby(&["A", "B", "C"]);
    room.set_impostor_categories(&id("p1"), &["minecraft".to_owned()])
        .expect("Host");
    start(&mut room, 6);
    let secret = game(&room).secret();
    assert_eq!(secret.category.as_deref(), Some("Minecraft"));
    assert!(secret.impostor_word.is_some());
}

#[test]
fn valorant_hat_wortpaare() {
    let mut room = lobby(&["A", "B", "C"]);
    room.set_impostor_categories(&id("p1"), &["valorant".to_owned()])
        .expect("Host");
    start(&mut room, 6);
    let secret = game(&room).secret();
    assert_eq!(secret.category.as_deref(), Some("Valorant"));
    assert!(secret.impostor_word.is_some());
}

#[test]
fn promis_haben_wortpaare() {
    let mut room = lobby(&["A", "B", "C"]);
    room.set_impostor_categories(&id("p1"), &["celebrities".to_owned()])
        .expect("Host");
    start(&mut room, 6);
    let secret = game(&room).secret();
    assert_eq!(secret.category.as_deref(), Some("Promis"));
    assert!(secret.impostor_word.is_some());
}

#[test]
fn naechste_runde_bleibt_impostor2() {
    let mut room = started(&["A", "B", "C"], 5);
    finish_voting(&mut room);
    all_ready(&mut room);
    room.next_round(&id("p1"), &mut rng(5)).expect("alle bereit");
    assert_eq!(room.round(), 2);
    assert_eq!(game(&room).game_type(), GameType::Impostor2);
}

#[test]
fn jedes_wort_der_paare_kommt_mal_zur_crew() {
    let crew_words: HashSet<String> = (0..60)
        .map(|seed| game(&started(&["A", "B", "C"], seed)).secret().clone())
        .filter(|secret| secret.category.is_some())
        .map(|secret| secret.word)
        .collect();
    let pairs = impostor_words::pairs_in(Language::De, &impostor_words::category_ids());
    let impostor_side_seen = pairs
        .iter()
        .any(|pair| crew_words.contains(pair.impostor_word.as_ref().expect("Paar")));
    assert!(
        impostor_side_seen,
        "Das zweite Wort eines Paares soll auch mal die Crew bekommen"
    );
}

#[test]
fn eigenes_wortpaar_vom_host() {
    let mut room = lobby(&["A", "B", "C", "D"]);
    room.configure_impostor(&id("p1"), true, "Friedrich Merz", "KI")
        .expect("Host");
    let host_settings = room.view_for(&id("p1")).expect("Ansicht").impostor_settings;
    assert_eq!(host_settings.custom_impostor_word.as_deref(), Some("KI"));
    let other_settings = room.view_for(&id("p2")).expect("Ansicht").impostor_settings;
    assert_eq!(other_settings.custom_impostor_word, None);

    start(&mut room, 3);
    let secret = game(&room).secret().clone();
    assert_eq!(secret.word, "Friedrich Merz");
    assert_eq!(secret.impostor_word.as_deref(), Some("KI"));
    assert_eq!(view(&room, &id("p1")).part, Part::GameMaster);
    assert_eq!(view(&room, &impostor_of(&room)).word.as_deref(), Some("KI"));
}

#[test]
fn eigenes_wort_ohne_impostor_wort_blockiert_den_start() {
    let mut room = lobby(&["A", "B", "C", "D"]);
    room.configure_impostor(&id("p1"), true, "Friedrich Merz", "")
        .expect("Host");
    all_ready(&mut room);
    assert_error(room.start(&id("p1"), &mut rng(1)), "hint.impostor2.impostorWordMissing");
}

#[test]
fn impostor_wort_ohne_crew_wort_wird_abgelehnt() {
    let mut room = lobby(&["A", "B", "C"]);
    assert_error(
        room.configure_impostor(&id("p1"), true, "", "KI"),
        "error.impostor2.crewWordMissing",
    );
}

#[test]
fn gleiche_woerter_werden_abgelehnt() {
    let mut room = lobby(&["A", "B", "C"]);
    assert_error(
        room.configure_impostor(&id("p1"), true, "Kaffee", " kaffee "),
        "error.impostor2.sameWords",
    );
}

#[test]
fn impostor_ignoriert_das_impostor_wort() {
    let mut room = common::room_with(&clock(), &["A", "B", "C", "D"]);
    room.configure_impostor(&id("p1"), true, "Leuchtturm", "Turm")
        .expect("Host");
    start(&mut room, 3);
    assert_eq!(game(&room).secret().impostor_word, None);
    assert_eq!(view(&room, &impostor_of(&room)).part, Part::Impostor);
}

#[test]
fn jede_kategorie_hat_gleich_viele_paare_in_beiden_sprachen() {
    for category in impostor_words::category_ids() {
        let ids = [category.clone()];
        let de = impostor_words::pairs_in(Language::De, &ids);
        let en = impostor_words::pairs_in(Language::En, &ids);
        assert!(!de.is_empty(), "{category} hat keine Paare");
        assert_eq!(de.len(), en.len(), "{category}");
    }
}

#[test]
fn paare_bestehen_aus_zwei_verschiedenen_woertern() {
    for language in Language::ALL {
        for pair in impostor_words::pairs_in(language, &impostor_words::category_ids()) {
            assert_ne!(Some(&pair.word), pair.impostor_word.as_ref());
        }
    }
}

/// Startet eine Runde in „Orte“, wahlweise mit zufälligem Impostor-Wort.
fn places_round(random_impostor_word: bool, seed: u64) -> werwolf::game::SecretWord {
    let mut room = lobby(&["A", "B", "C"]);
    room.set_impostor_categories(&id("p1"), &["places".to_owned()])
        .expect("Host");
    room.set_impostor_options(&id("p1"), 1, true, true, random_impostor_word)
        .expect("Host");
    start(&mut room, seed);
    game(&room).secret().clone()
}

fn partner_of(word: &str) -> String {
    impostor_words::pairs_in(Language::De, &["places".to_owned()])
        .into_iter()
        .find_map(|pair| {
            let partner = pair.impostor_word.expect("Paar");
            if pair.word == word {
                Some(partner)
            } else if partner == word {
                Some(pair.word)
            } else {
                None
            }
        })
        .expect("Wort stammt aus einem Paar")
}

#[test]
fn ohne_zufall_bekommt_der_impostor_das_gegenstueck() {
    for seed in 0..20 {
        let secret = places_round(false, seed);
        assert_eq!(secret.impostor_word, Some(partner_of(&secret.word)));
    }
}

#[test]
fn zufaelliges_impostor_wort_kommt_aus_derselben_kategorie() {
    let ids = ["places".to_owned()];
    let pool: HashSet<String> = impostor_words::words_in(Language::De, &ids)
        .into_iter()
        .map(|w| w.word)
        .chain(
            impostor_words::pairs_in(Language::De, &ids)
                .into_iter()
                .flat_map(|p| [p.word, p.impostor_word.expect("Paar")]),
        )
        .collect();
    let (mut partner, mut other) = (0, 0);
    for seed in 0..300 {
        let secret = places_round(true, seed);
        let impostor_word = secret.impostor_word.clone().expect("Impostor2");
        assert!(pool.contains(&impostor_word), "{impostor_word} ist kein Ort");
        assert_ne!(impostor_word, secret.word);
        if impostor_word == partner_of(&secret.word) {
            partner += 1;
        } else {
            other += 1;
        }
    }
    assert!(other > 0, "nie ein anderes Wort");
    assert!(partner > 0, "das Gegenstück kam nie, soll aber möglich sein");
}

#[test]
fn zufaelliges_impostor_wort_ist_anfangs_aus_und_fuer_alle_sichtbar() {
    let mut room = lobby(&["A", "B", "C"]);
    let settings = |room: &Room| room.view_for(&id("p2")).expect("Ansicht").impostor_settings;
    assert!(!settings(&room).random_impostor_word);
    room.set_impostor_options(&id("p1"), 1, true, true, true).expect("Host");
    assert!(settings(&room).random_impostor_word);
}
