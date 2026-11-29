mod common;

use std::collections::HashSet;

use common::*;
use werwolf::game::{Game, GameType, Room, impostor_words, roles};
use werwolf::i18n::{self, Language, Text};

fn lobby(names: &[&str]) -> Room {
    room_with(&clock_at("2026-11-26T18:00:00Z"), names)
}

#[test]
fn unbekannte_sprache_ist_deutsch() {
    assert_eq!(Language::parse(Some("en")), Language::En);
    assert_eq!(Language::parse(Some("de")), Language::De);
    assert_eq!(Language::parse(None), Language::De);
    assert_eq!(Language::parse(Some("fr")), Language::De);
}

#[test]
fn beide_sprachdateien_haben_dieselben_schluessel() {
    let german: HashSet<&str> = i18n::keys(Language::De).collect();
    let english: HashSet<&str> = i18n::keys(Language::En).collect();
    assert!(!german.is_empty());
    assert_eq!(german, english);
}

#[test]
fn jedes_spiel_hat_name_und_beschreibung() {
    for game in GameType::ALL {
        for text in [game.display_name(), game.description()] {
            assert_ne!(text.in_language(Language::De), text.key());
        }
    }
}

#[test]
fn jeder_sieht_die_lobby_in_seiner_sprache() {
    let mut room = lobby(&["Anna", "Ben"]);
    room.set_language(&id("p2"), Language::En).expect("im Raum");
    let german = room.view_for(&id("p1")).expect("Ansicht");
    let english = room.view_for(&id("p2")).expect("Ansicht");
    assert_eq!(
        german.start_hint.as_deref(),
        Some("Noch 1 Spieler, dann kann es losgehen.")
    );
    assert_eq!(
        english.start_hint.as_deref(),
        Some("Still missing: 1 player(s), then you can start.")
    );
    assert_eq!(german.games[0].name, "Werwolf");
    assert_eq!(english.games[0].name, "Werewolf");
    assert_eq!(german.impostor_settings.category_names[0], "Tiere");
    assert_eq!(english.impostor_settings.category_names[0], "Animals");
    assert_eq!(
        german.impostor_settings.all_categories,
        english.impostor_settings.all_categories
    );
}

#[test]
fn fehlermeldung_gibt_es_in_beiden_sprachen() {
    let mut room = lobby(&["Anna"]);
    let error = room.add_player("anna").expect_err("Name vergeben");
    assert_eq!(error.to_string(), "Der Name \"anna\" ist schon vergeben.");
    assert_eq!(error.message_in(Language::En), "The name \"anna\" is already taken.");
}

#[test]
fn text_im_text_wird_mit_uebersetzt() {
    let locked = Text::new("hint.locked").arg(GameType::GeoBingo.display_name());
    assert_eq!(locked.in_language(Language::De), "Geo-Bingo ist bald verfügbar.");
    assert_eq!(locked.in_language(Language::En), "Geo Bingo is coming soon.");
}

#[test]
fn spielinhalte_kommen_in_der_sprache_der_spielleitung() {
    let mut room = lobby(&["Anna", "Ben", "Carl"]);
    room.set_language(&id("p1"), Language::En).expect("im Raum");
    start(&mut room, 1);
    let Some(Game::Impostor(game)) = room.game() else {
        panic!("Impostor erwartet");
    };
    let english = impostor_words::words_in(Language::En, &impostor_words::category_ids());
    assert!(english.contains(game.secret()), "{}", game.secret().word);
}

#[test]
fn rollenkarte_in_der_sprache_des_spielers() {
    let mut room = lobby(&["Anna", "Ben", "Carl", "Dora"]);
    room.set_language(&id("p2"), Language::En).expect("im Raum");
    room.select_game(&id("p1"), GameType::Werwolf).expect("wählbar");
    room.configure_werwolf(&id("p1"), Some(1), Some(&[]), false)
        .expect("gültig");
    start(&mut room, 1);
    let Some(Game::Werwolf(game)) = room.game() else {
        panic!("Werwolf erwartet");
    };
    for (player, language) in [("p1", Language::De), ("p2", Language::En)] {
        let card = room
            .view_for(&id(player))
            .expect("Ansicht")
            .werwolf
            .expect("läuft")
            .role
            .expect("Karte");
        let role = game.role_of(&id(player)).expect("Rolle");
        assert_eq!(card.name, roles::by_id(&role.id, language).expect("bekannt").name);
    }
}
