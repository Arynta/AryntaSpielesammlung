mod common;

use std::collections::HashSet;

use common::*;
use werwolf::game::{
    Game, GameType, ImpostorGame, ImpostorOptions, ImpostorWordDistance, MAX_PLAYERS, MAX_WORD_LENGTH, Part, Phase,
    PlayerId, Room, impostor_words,
};
use werwolf::i18n::Language;

fn lobby(names: &[&str]) -> Room {
    let mut room = common::room_with(&clock(), names);
    room.select_game(&id("p1"), GameType::Impostor).expect("wählbar");
    room
}

fn started(names: &[&str]) -> Room {
    let mut room = lobby(names);
    start(&mut room, 3);
    room
}

fn game(room: &Room) -> &ImpostorGame {
    match room.game() {
        Some(Game::Impostor(game)) => game,
        other => panic!("kein Impostor: {other:?}"),
    }
}

/// Der Impostor, wenn es genau einen gibt.
fn impostor_of(room: &Room) -> PlayerId {
    let impostors = game(room).impostors();
    assert_eq!(impostors.len(), 1);
    impostors[0].clone()
}

/// Erster Mitspieler, der weder der Impostor noch in `except` ist.
fn crew_member(room: &Room, except: &[&PlayerId]) -> PlayerId {
    let impostor = impostor_of(room);
    ids(room)
        .into_iter()
        .find(|p| *p != impostor && !except.contains(&p))
        .expect("Crew")
}

/// Vier Spieler in der Abstimmung: der Impostor und die Mitspieler a, b, c.
struct Four {
    room: Room,
    impostor: PlayerId,
    a: PlayerId,
    b: PlayerId,
    c: PlayerId,
}

fn voting_with_four() -> Four {
    let mut room = started(&["A", "B", "C", "D"]);
    room.start_voting(&id("p1")).expect("Host");
    let a = crew_member(&room, &[]);
    let b = crew_member(&room, &[&a]);
    let c = crew_member(&room, &[&a, &b]);
    Four {
        impostor: impostor_of(&room),
        room,
        a,
        b,
        c,
    }
}

fn finish_voting(room: &mut Room) {
    room.start_voting(&id("p1")).expect("Host");
    let impostor = impostor_of(room);
    let other = crew_member(room, &[]);
    for player in ids(room) {
        let target = if player == impostor { &other } else { &impostor };
        room.vote(&player, target).expect("gültige Stimme");
    }
}

fn finished_round() -> Room {
    let mut room = started(&["A", "B", "C"]);
    finish_voting(&mut room);
    assert_eq!(room.phase(), Phase::Result);
    room
}

fn vote(room: &mut Room, voter: &PlayerId, target: &PlayerId) {
    room.vote(voter, target).expect("gültige Stimme");
}

fn view(room: &Room, player: &PlayerId) -> werwolf::game::ImpostorView {
    room.view_for(player)
        .expect("Ansicht")
        .impostor
        .expect("Impostor läuft")
}

// ---- Start -------------------------------------------------------------

#[test]
fn drei_spieler_reichen() {
    let room = started(&["A", "B", "C"]);
    assert_eq!(room.phase(), Phase::Word);
    assert_eq!(room.round(), 1);
}

#[test]
fn zwei_spieler_reichen_nicht() {
    let mut room = lobby(&["A", "B"]);
    all_ready(&mut room);
    assert_error(room.start(&id("p1"), &mut rng(1)), "hint.missingPlayers");
}

#[test]
fn genau_ein_impostor_und_alle_anderen_kennen_das_wort() {
    let room = started(&["A", "B", "C", "D", "E"]);
    let mut impostors = 0;
    for player in ids(&room) {
        let view = view(&room, &player);
        if view.part == Part::Impostor {
            impostors += 1;
            assert_eq!(view.word, None, "Der Impostor darf das Wort nicht sehen");
        } else {
            assert_eq!(view.part, Part::Crew);
            assert_eq!(view.word.as_ref(), Some(&game(&room).secret().word));
        }
    }
    assert_eq!(impostors, 1);
}

#[test]
fn niemand_erfaehrt_vor_der_aufloesung_wer_der_impostor_ist() {
    let mut room = started(&["A", "B", "C", "D"]);
    room.start_voting(&id("p1")).expect("Host");
    for player in ids(&room) {
        assert!(view(&room, &player).result.is_none());
    }
}

#[test]
fn impostor_sieht_kategorie_nur_wenn_eingeschaltet() {
    let with_category = started(&["A", "B", "C"]);
    assert!(view(&with_category, &impostor_of(&with_category)).category.is_some());

    let mut without_category = lobby(&["A", "B", "C"]);
    without_category
        .configure_impostor(&id("p1"), false, "", "")
        .expect("Host");
    start(&mut without_category, 3);
    assert_eq!(view(&without_category, &impostor_of(&without_category)).category, None);
}

// ---- Eigenes Wort ------------------------------------------------------

#[test]
fn eigenes_wort_sieht_nur_der_host() {
    let mut room = lobby(&["A", "B", "C", "D"]);
    room.configure_impostor(&id("p1"), true, "  Leuchtturm ", "")
        .expect("Host");
    let host = room.view_for(&id("p1")).expect("Ansicht").impostor_settings;
    assert_eq!(host.custom_word.as_deref(), Some("Leuchtturm"));
    let other = room.view_for(&id("p2")).expect("Ansicht").impostor_settings;
    assert_eq!(other.custom_word, None);
    assert!(other.custom_word_set);
}

#[test]
fn mit_eigenem_wort_spielt_der_host_nicht_mit() {
    let mut room = lobby(&["A", "B", "C", "D"]);
    room.configure_impostor(&id("p1"), true, "Leuchtturm", "")
        .expect("Host");
    start(&mut room, 3);
    let host = view(&room, &id("p1"));
    assert_eq!(host.part, Part::GameMaster);
    assert_eq!(host.word.as_deref(), Some("Leuchtturm"));
    assert!(!host.participant_ids.contains(&id("p1")));
    assert_ne!(impostor_of(&room), id("p1"));
}

#[test]
fn mit_eigenem_wort_braucht_es_drei_spieler_ohne_host() {
    let mut room = lobby(&["A", "B", "C"]);
    room.configure_impostor(&id("p1"), true, "Leuchtturm", "")
        .expect("Host");
    all_ready(&mut room);
    assert_eq!(
        room.view_for(&id("p1")).expect("Ansicht").start_hint.as_deref(),
        Some("Noch 1 Spieler (ohne Spielleitung), dann kann es losgehen.")
    );
    assert_error(
        room.start(&id("p1"), &mut rng(3)),
        "hint.missingPlayersWithoutGameMaster",
    );
}

#[test]
fn eigenes_wort_gilt_nur_eine_runde() {
    let mut room = lobby(&["A", "B", "C", "D"]);
    room.configure_impostor(&id("p1"), true, "Leuchtturm", "")
        .expect("Host");
    start(&mut room, 3);
    let settings = room.view_for(&id("p1")).expect("Ansicht").impostor_settings;
    assert_eq!(settings.custom_word, None);
}

#[test]
fn zu_langes_wort_wird_abgelehnt() {
    let mut room = lobby(&["A", "B", "C"]);
    assert_error(
        room.configure_impostor(&id("p1"), true, &"x".repeat(MAX_WORD_LENGTH + 1), ""),
        "error.impostor.wordTooLong",
    );
}

#[test]
fn einstellung_aendern_setzt_bereit_zurueck() {
    let mut room = lobby(&["A", "B", "C"]);
    all_ready(&mut room);
    room.configure_impostor(&id("p1"), false, "", "").expect("Host");
    assert_all_ready(&room, false);
}

// ---- Abstimmung --------------------------------------------------------

#[test]
fn abstimmen_geht_erst_nach_start_der_abstimmung() {
    let mut room = started(&["A", "B", "C"]);
    assert_error(room.vote(&id("p1"), &id("p2")), "error.impostor.noVoting");
}

#[test]
fn nicht_fuer_sich_selbst_stimmen() {
    let mut room = started(&["A", "B", "C"]);
    room.start_voting(&id("p1")).expect("Host");
    assert_error(room.vote(&id("p1"), &id("p1")), "error.impostor.selfVote");
}

#[test]
fn mehrheit_findet_den_impostor() {
    let room = finished_round();
    let result = view(&room, &id("p2")).result.expect("Ergebnis");
    assert!(result.impostor_caught);
    assert_eq!(result.impostor_ids[0], impostor_of(&room));
    assert_eq!(result.word, game(&room).secret().word);
    assert_eq!(result.votes[0].votes, 2, "meiste Stimmen zuerst");
}

#[test]
fn knappe_mehrheit_reicht() {
    let Four {
        mut room,
        impostor,
        a,
        b,
        c,
    } = voting_with_four();
    vote(&mut room, &b, &impostor);
    vote(&mut room, &c, &impostor);
    vote(&mut room, &impostor, &a);
    vote(&mut room, &a, &b);
    // Impostor 2, a 1, b 1
    assert_eq!(room.phase(), Phase::Result);
    assert!(game(&room).impostor_caught());
}

#[test]
fn bei_gleichstand_gewinnt_der_impostor() {
    let Four {
        mut room,
        impostor,
        a,
        b,
        c,
    } = voting_with_four();
    vote(&mut room, &c, &impostor);
    vote(&mut room, &a, &impostor);
    vote(&mut room, &impostor, &a);
    vote(&mut room, &b, &a);
    // Impostor 2, a 2
    assert_eq!(room.phase(), Phase::Result);
    assert!(!game(&room).impostor_caught());
}

#[test]
fn mehrheit_liegt_falsch() {
    let Four {
        mut room,
        impostor,
        a,
        b,
        c,
    } = voting_with_four();
    vote(&mut room, &a, &impostor);
    vote(&mut room, &impostor, &b);
    vote(&mut room, &c, &b);
    vote(&mut room, &b, &c);
    // Impostor 1, b 2, c 1
    assert_eq!(room.phase(), Phase::Result);
    assert!(!game(&room).impostor_caught());
}

#[test]
fn stimme_kann_geaendert_werden() {
    let Four {
        mut room,
        impostor,
        a,
        b,
        ..
    } = voting_with_four();
    vote(&mut room, &a, &b);
    vote(&mut room, &a, &impostor);
    assert_eq!(view(&room, &a).your_vote, Some(impostor));
    assert_eq!(room.phase(), Phase::Voting);
}

#[test]
fn offline_spieler_blockieren_die_abstimmung_nicht() {
    let Four {
        mut room,
        impostor,
        a,
        b,
        c,
    } = voting_with_four();
    vote(&mut room, &a, &impostor);
    vote(&mut room, &b, &impostor);
    vote(&mut room, &impostor, &a);
    assert_eq!(room.phase(), Phase::Voting);
    room.set_connected(&c, false);
    assert_eq!(room.phase(), Phase::Result);
}

#[test]
fn ansicht_zeigt_wer_schon_abgestimmt_hat_aber_nicht_wofuer() {
    let mut room = started(&["A", "B", "C"]);
    room.start_voting(&id("p1")).expect("Host");
    let voter = crew_member(&room, &[]);
    let target = impostor_of(&room);
    vote(&mut room, &voter, &target);
    let other = view(&room, &target);
    assert_eq!(other.voted_ids, std::slice::from_ref(&voter));
    assert_eq!(other.your_vote, None);
    assert_eq!(view(&room, &voter).your_vote, Some(target));
}

// ---- Nächste Runde -----------------------------------------------------

#[test]
fn naechste_runde_erst_wenn_alle_bereit() {
    let mut room = finished_round();
    assert_error(room.next_round(&id("p1"), &mut rng(4)), "hint.waitForReady");
    all_ready(&mut room);
    let old_word = game(&room).secret().word.clone();
    room.next_round(&id("p1"), &mut rng(4)).expect("alle bereit");
    assert_eq!(room.phase(), Phase::Word);
    assert_eq!(room.round(), 2);
    assert_ne!(
        game(&room).secret().word,
        old_word,
        "Ein Wort soll nicht direkt wiederkommen"
    );
}

#[test]
fn bereit_geht_nur_zwischen_den_runden() {
    let mut room = started(&["A", "B", "C"]);
    assert_error(room.set_ready(&id("p2"), true), "error.room.roundRunning");
}

#[test]
fn zurueck_in_die_lobby_nach_der_aufloesung() {
    let mut room = finished_round();
    room.back_to_lobby(&id("p1")).expect("Host");
    assert_eq!(room.phase(), Phase::Lobby);
    assert_eq!(room.selected_game(), GameType::Impostor);
}

// ---- Kategorien --------------------------------------------------------

/// Minecraft und Valorant muss man bewusst anhaken, sonst bekommen Leute ohne Spielerfahrung „Redstone-Verstärker“.
#[test]
fn anfangs_sind_alle_kategorien_ausser_minecraft_und_valorant_gewaehlt() {
    let settings = lobby(&["A"]).view_for(&id("p1")).expect("Ansicht").impostor_settings;
    let mut expected = impostor_words::category_ids();
    expected.retain(|id| id != "minecraft" && id != "valorant");
    assert_eq!(settings.selected_categories, expected);
    assert!(settings.all_categories.contains(&"minecraft".to_owned()));
    assert_eq!(settings.all_categories, impostor_words::category_ids());
    assert_eq!(settings.category_names, impostor_words::category_names(Language::De));
}

#[test]
fn wort_kommt_nur_aus_gewaehlten_kategorien() {
    let mut room = lobby(&["A", "B", "C"]);
    room.set_impostor_categories(&id("p1"), &words(&["animals"]))
        .expect("Host");
    for round in 1..=5 {
        all_ready(&mut room);
        if round == 1 {
            room.start(&id("p1"), &mut rng(round)).expect("startet");
        } else {
            room.next_round(&id("p1"), &mut rng(round)).expect("nächste Runde");
        }
        assert_eq!(game(&room).secret().category.as_deref(), Some("Tiere"));
        finish_voting(&mut room);
    }
}

#[test]
fn minecraft_ist_waehlbar() {
    let mut room = lobby(&["A", "B", "C"]);
    room.set_impostor_categories(&id("p1"), &words(&["minecraft"]))
        .expect("Host");
    start(&mut room, 4);
    assert_eq!(game(&room).secret().category.as_deref(), Some("Minecraft"));
}

#[test]
fn mindestens_eine_kategorie() {
    let mut room = lobby(&["A"]);
    assert_error(
        room.set_impostor_categories(&id("p1"), &[]),
        "error.impostor.noCategory",
    );
}

#[test]
fn unbekannte_kategorie_wird_abgelehnt() {
    let mut room = lobby(&["A"]);
    assert_error(
        room.set_impostor_categories(&id("p1"), &words(&["animals", "Quatsch"])),
        "error.impostor.unknownCategory",
    );
}

#[test]
fn nur_der_host_waehlt_kategorien() {
    let mut room = lobby(&["A", "B"]);
    assert_error(
        room.set_impostor_categories(&id("p2"), &words(&["animals"])),
        "error.room.hostOnly",
    );
}

#[test]
fn kategorien_aendern_setzt_bereit_zurueck() {
    let mut room = lobby(&["A", "B", "C"]);
    all_ready(&mut room);
    room.set_impostor_categories(&id("p1"), &words(&["places", "animals"]))
        .expect("Host");
    assert_all_ready(&room, false);
    // Reihenfolge wie in der Wortliste, egal wie sie geschickt wurde
    let settings = room.view_for(&id("p1")).expect("Ansicht").impostor_settings;
    assert_eq!(settings.selected_categories, words(&["animals", "places"]));
}

// ---- Mehrere Impostor und Startspieler ---------------------------------

fn started_with_options(impostors: i32, random_start: bool, seed: u64, names: &[&str]) -> Room {
    let mut room = lobby(names);
    room.set_player_limit(&id("p1"), i32::try_from(MAX_PLAYERS).expect("passt"))
        .expect("Host");
    room.set_impostor_options(&id("p1"), impostors, random_start, true, ImpostorWordDistance::Pair)
        .expect("Host");
    start(&mut room, seed);
    room
}

const SIX: [&str; 6] = ["A", "B", "C", "D", "E", "F"];

#[test]
fn mehrere_impostor_kennen_sich_gegenseitig() {
    let room = started_with_options(2, true, 3, &SIX);
    let impostors = game(&room).impostors();
    assert_eq!(impostors.len(), 2);
    for player in room.players() {
        let fellows = view(&room, player.id()).fellow_impostors;
        if impostors.contains(player.id()) {
            assert_eq!(fellows.len(), 1);
            assert_ne!(fellows[0], player.name());
        } else {
            assert!(fellows.is_empty(), "Die Crew erfährt nichts über die Impostor");
        }
    }
}

#[test]
fn nicht_mehr_impostor_als_mitspieler() {
    let mut room = lobby(&["A", "B", "C", "D", "E"]);
    room.set_impostor_options(&id("p1"), 6, true, true, ImpostorWordDistance::Pair)
        .expect("Host");
    all_ready(&mut room);
    assert_eq!(
        room.view_for(&id("p1")).expect("Ansicht").start_hint.as_deref(),
        Some("Für 6 Impostor braucht es mindestens 6 Mitspieler.")
    );
    assert_error(room.start(&id("p1"), &mut rng(1)), "hint.impostor.minPlayersFor");
}

#[test]
fn alle_koennen_impostor_sein() {
    let room = started_with_options(5, true, 3, &["A", "B", "C", "D", "E"]);
    for player in ids(&room) {
        let view = view(&room, &player);
        assert_eq!(view.part, Part::Impostor);
        assert_eq!(view.word, None);
    }
    // Ohne Crew wird der Startspieler unter allen gelost
    assert!(game(&room).start_player().is_some());
}

#[test]
fn ausgeschaltet_sehen_sich_impostor_nicht() {
    let mut room = lobby(&SIX);
    room.set_impostor_options(&id("p1"), 2, true, false, ImpostorWordDistance::Pair)
        .expect("Host");
    assert!(
        !room
            .view_for(&id("p2"))
            .expect("Ansicht")
            .impostor_settings
            .impostors_see_each_other
    );
    start(&mut room, 3);
    for player in ids(&room) {
        assert!(view(&room, &player).fellow_impostors.is_empty());
    }
}

#[test]
fn hoechstzahl_ist_die_zahl_der_mitspieler() {
    let max = |room: &Room| {
        room.view_for(&id("p1"))
            .expect("Ansicht")
            .impostor_settings
            .max_impostor_count
    };
    let mut room = lobby(&["A", "B", "C", "D"]);
    assert_eq!(max(&room), 4);
    room.configure_impostor(&id("p1"), true, "Leuchtturm", "")
        .expect("Host");
    assert_eq!(max(&room), 3, "Die Spielleitung spielt nicht mit");
}

#[test]
fn impostor_anzahl_hat_grenzen() {
    let mut room = lobby(&["A", "B", "C"]);
    let too_many = i32::try_from(ImpostorOptions::MAX_IMPOSTORS).expect("passt") + 1;
    for count in [-1, 0, too_many] {
        assert_error(
            room.set_impostor_options(&id("p1"), count, true, true, ImpostorWordDistance::Pair),
            "error.impostor.count",
        );
    }
    assert_error(
        room.set_impostor_options(&id("p2"), 1, true, true, ImpostorWordDistance::Pair),
        "error.room.hostOnly",
    );
}

#[test]
fn impostor_optionen_setzen_bereit_zurueck() {
    let mut room = lobby(&["A", "B", "C"]);
    all_ready(&mut room);
    room.set_impostor_options(&id("p1"), 1, false, true, ImpostorWordDistance::Pair)
        .expect("Host");
    assert_all_ready(&room, false);
    assert!(
        !room
            .view_for(&id("p2"))
            .expect("Ansicht")
            .impostor_settings
            .random_start_player
    );
}

/// Käme der Startspieler nur aus der Crew, wüssten alle: Wer anfängt, ist kein Impostor.
#[test]
fn startspieler_kann_auch_ein_impostor_sein() {
    let mut impostor_started = false;
    for seed in 0..40 {
        let room = started_with_options(2, true, seed, &SIX);
        let start = game(&room).start_player().expect("gelost").clone();
        impostor_started |= game(&room).impostors().contains(&start);
        assert_eq!(view(&room, &id("p2")).start_player_id, Some(start));
    }
    assert!(impostor_started, "Auch ein Impostor muss mal anfangen");
}

#[test]
fn ohne_startspieler_wird_keiner_gelost() {
    let room = started_with_options(1, false, 3, &["A", "B", "C"]);
    assert_eq!(game(&room).start_player(), None);
}

#[test]
fn ein_erwischter_impostor_reicht_fuer_die_crew() {
    let mut room = started_with_options(2, true, 5, &SIX);
    room.start_voting(&id("p1")).expect("Host");
    let target = game(&room).impostors()[0].clone();
    let other = ids(&room).into_iter().find(|p| *p != target).expect("andere");
    for player in ids(&room) {
        let choice = if player == target { &other } else { &target };
        vote(&mut room, &player, choice);
    }
    let result = view(&room, &id("p1")).result.expect("Ergebnis");
    assert!(result.impostor_caught);
    assert_eq!(result.impostor_names.len(), 2);
}

#[test]
fn wortliste_hat_keine_doppelten() {
    let categories = impostor_words::category_ids();
    for language in Language::ALL {
        let all = impostor_words::words_in(language, &categories);
        let unique: HashSet<&str> = all.iter().map(|w| w.word.as_str()).collect();
        assert_eq!(unique.len(), all.len());
        assert!(all.len() >= 100);
        assert_eq!(impostor_words::category_names(language).len(), categories.len());
    }
}

/// (Punkte gesamt, Punkte dieser Runde) nach der Auflösung.
fn points(room: &Room, player: &PlayerId) -> (u32, u32) {
    let scores = view(room, player).result.expect("Ergebnis").scores;
    let own = scores.iter().find(|s| &s.player_id == player).expect("steht drin");
    (own.score, own.gained)
}

#[test]
fn richtige_stimme_gibt_einen_punkt_erwischter_impostor_keinen() {
    let Four {
        mut room,
        impostor,
        a,
        b,
        c,
    } = voting_with_four();
    vote(&mut room, &a, &impostor);
    vote(&mut room, &b, &impostor);
    vote(&mut room, &c, &a);
    vote(&mut room, &impostor, &a);
    // Gleichstand 2:2, der Impostor entwischt. Wer richtig lag, bekommt trotzdem seinen Punkt
    assert_eq!(points(&room, &a), (1, 1));
    assert_eq!(points(&room, &c), (0, 0));
    assert_eq!(points(&room, &impostor), (2, 2));
}

#[test]
fn erwischter_impostor_bekommt_nichts() {
    let room = finished_round();
    let impostor = impostor_of(&room);
    assert!(game(&room).impostor_caught());
    assert_eq!(points(&room, &impostor), (0, 0));
}

#[test]
fn punkte_zaehlen_ueber_runden_und_die_lobby_hinweg() {
    let mut room = finished_round();
    let first: Vec<u32> = ids(&room).iter().map(|p| points(&room, p).0).collect();
    assert!(first.iter().sum::<u32>() > 0);

    all_ready(&mut room);
    room.next_round(&id("p1"), &mut rng(5)).expect("Host");
    finish_voting(&mut room);
    let second: Vec<u32> = ids(&room).iter().map(|p| points(&room, p).0).collect();
    let gained: Vec<u32> = ids(&room).iter().map(|p| points(&room, p).1).collect();
    for i in 0..first.len() {
        assert_eq!(second[i], first[i] + gained[i]);
    }

    room.back_to_lobby(&id("p1")).expect("Host");
    start(&mut room, 9);
    // Eine abgebrochene Runde bringt nichts
    room.back_to_lobby(&id("p1")).expect("Host");
    start(&mut room, 11);
    finish_voting(&mut room);
    for (i, player) in ids(&room).iter().enumerate() {
        let (score, gained) = points(&room, player);
        assert_eq!(score, second[i] + gained);
    }
}

#[test]
fn vor_der_aufloesung_verraten_keine_punkte_den_impostor() {
    let Four {
        mut room, impostor, a, ..
    } = voting_with_four();
    vote(&mut room, &a, &impostor);
    assert!(view(&room, &a).result.is_none());
    assert_eq!(game(&room).points_of(&a), 0);
}
