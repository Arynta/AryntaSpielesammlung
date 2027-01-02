//! Lobby, Raumverwaltung und Werwolf.

mod common;

use common::*;
use std::sync::Arc;

use werwolf::clock::ManualClock;
use werwolf::error::GameResult;
use werwolf::game::{
    Game, GameType, ImpostorWordDistance, MAX_PLAYERS, MAX_ROOMS, MIN_PLAYER_LIMIT, Phase, Role, Room, RoomCode,
    RoomRegistry, RoomSettings, WerwolfGame, role_distribution, roles,
};
use werwolf::i18n::Language;

/// Raum mit Werwolf als Spiel, weil die meisten Tests hier Werwolf prüfen.
fn werwolf_lobby(names: &[&str]) -> Room {
    let mut room = room_with(&clock(), names);
    if !names.is_empty() {
        room.select_game(&id("p1"), GameType::Werwolf).expect("wählbar");
    }
    room
}

fn started_werwolf(names: &[&str]) -> Room {
    let mut room = werwolf_lobby(names);
    start(&mut room, 42);
    room
}

fn werwolf_game(room: &Room) -> &WerwolfGame {
    match room.game() {
        Some(Game::Werwolf(game)) => game,
        other => panic!("kein Werwolf: {other:?}"),
    }
}

fn dealt_roles(room: &Room) -> Vec<&'static Role> {
    let game = werwolf_game(room);
    room.players()
        .map(|p| game.role_of(p.id()).expect("jeder hat eine Rolle"))
        .collect()
}

fn count(cards: &[&Role], role: &str) -> usize {
    cards.iter().filter(|card| card.id == role).count()
}

fn registry(max_rooms_per_address: usize) -> RoomRegistry {
    RoomRegistry::new(clock(), &mut rng(7), RoomSettings::default(), max_rooms_per_address)
}

// ---- Lobby -------------------------------------------------------------

#[test]
fn erster_spieler_wird_spielleitung() {
    let room = werwolf_lobby(&["Richard", "Anna"]);
    assert_eq!(room.host_id(), Some(&id("p1")));
}

#[test]
fn namen_muessen_eindeutig_sein() {
    let mut room = werwolf_lobby(&["Richard"]);
    assert_error(room.add_player("  richard "), "error.name.taken");
}

#[test]
fn leerer_name_wird_abgelehnt() {
    let mut room = werwolf_lobby(&[]);
    assert_error(room.add_player("   "), "error.name.empty");
}

#[test]
fn zu_langer_name_wird_abgelehnt() {
    let mut room = werwolf_lobby(&[]);
    assert_error(room.add_player(&"x".repeat(21)), "error.name.tooLong");
    room.add_player(&"x".repeat(20)).unwrap();
}

#[test]
fn unsichtbare_zeichen_werden_entfernt() {
    let mut room = werwolf_lobby(&["Anna"]);
    // Zero-Width-Space und Schreibrichtungs-Umkehr
    assert_error(room.add_player("An\u{200B}na"), "error.name.taken");
    assert_error(room.add_player("\u{202E}Anna"), "error.name.taken");
    // Zählen als Buchstabe oder Zeichen, sind aber nicht zu sehen: Hangul-Füller, leere Braille-Zelle, Variante
    for invisible in [
        '\u{3164}',
        '\u{115F}',
        '\u{FFA0}',
        '\u{2800}',
        '\u{FE0F}',
        '\u{034F}',
        '\u{E0100}',
    ] {
        assert_error(room.add_player(&format!("Anna{invisible}")), "error.name.taken");
    }
    // Geschützte und doppelte Leerzeichen, Steuerzeichen
    let player = room.add_player("Ben\u{00A0} Bo\u{0007}").expect("gültig");
    assert_eq!(player.name(), "Ben Bo");
}

#[test]
fn zwei_schreibweisen_von_e_mit_strich_sind_derselbe_name() {
    let mut room = werwolf_lobby(&["Caf\u{00E9}"]);
    assert_error(room.add_player("Cafe\u{0301}"), "error.name.taken");
    assert_error(room.add_player("cafe\u{200B}\u{0301}"), "error.name.taken");
}

#[test]
fn zusammengesetzte_emojis_bleiben_ganz() {
    let mut room = werwolf_lobby(&[]);
    for name in [
        "\u{1F469}\u{200D}\u{1F467}",
        "Ben \u{2764}\u{FE0F}",
        "\u{1F44B}\u{1F3FD}",
        "\u{1F469}\u{1F3FD}\u{200D}\u{1F4BB}",
    ] {
        assert_eq!(room.add_player(name).expect("gültig").name(), name);
    }
    // Sieht fast gleich aus wie ein vergebener Name
    assert_error(room.add_player("\u{1F469}\u{1F467}"), "error.name.taken");
    assert_error(room.add_player("ben \u{2764}"), "error.name.taken");
    // Ohne Emoji daneben bleibt der Verbinder unsichtbar und fällt weg
    let player = room.add_player("\u{1F600}\u{200D}Eva\u{200D}").expect("gültig");
    assert_eq!(player.name(), "\u{1F600}Eva");
}

#[test]
fn nur_unsichtbare_zeichen_sind_kein_name() {
    let mut room = werwolf_lobby(&[]);
    assert_error(room.add_player("\u{200B}\u{200D}\u{2060}"), "error.name.empty");
}

#[test]
fn raum_limit_schuetzt_den_server() {
    let mut registry = registry(usize::MAX);
    for _ in 0..MAX_ROOMS {
        let room = registry.create_room(None).expect("noch Platz");
        room.add_player("Anna").expect("passt");
    }
    assert_error(registry.create_room(None).map(|_| ()), "error.rooms.tooMany");
}

#[test]
fn verlassene_raeume_sperren_den_server_nicht() {
    let clock = clock();
    let shared = Arc::<ManualClock>::clone(&clock);
    let mut registry = RoomRegistry::new(shared, &mut rng(7), RoomSettings::default(), usize::MAX);
    let paused = abandoned_room(&mut registry, "5.6.7.8");
    let crowded = abandoned_room(&mut registry, "1.2.3.4");
    clock.advance(seconds(1));
    for _ in 2..MAX_ROOMS {
        abandoned_room(&mut registry, "1.2.3.4");
    }
    registry
        .create_room(Some("9.9.9.9"))
        .expect("ein verlassener Raum macht Platz");
    assert_eq!(registry.len(), MAX_ROOMS);
    // Weichen muss die Adresse, die die meisten Räume belegt, nicht die Runde in der Pause
    assert!(registry.get_mut(&paused).is_some());
    assert!(registry.get_mut(&crowded).is_none());
}

fn abandoned_room(registry: &mut RoomRegistry, address: &str) -> RoomCode {
    let room = registry.create_room(Some(address)).expect("noch Platz");
    let player = room.add_player("Anna").expect("passt").id().clone();
    room.set_connected(&player, false);
    room.code().clone()
}

#[test]
fn eine_adresse_belegt_nicht_alle_raeume() {
    let mut registry = registry(2);
    let first = registry.create_room(Some("1.2.3.4")).expect("frei");
    first.add_player("Anna").expect("passt");
    let second = registry.create_room(Some("1.2.3.4")).expect("frei");
    let host = second.add_player("Ben").expect("passt").id().clone();
    let code = second.code().clone();
    assert_error(
        registry.create_room(Some("1.2.3.4")).map(|_| ()),
        "error.rooms.tooManyFromAddress",
    );
    // Andere Adressen sind davon nicht betroffen
    registry.create_room(Some("5.6.7.8")).unwrap();
    // Hat jeder den Raum verlassen (Seite zu), zählt er nicht mehr
    registry.get_mut(&code).expect("da").set_connected(&host, false);
    registry.create_room(Some("1.2.3.4")).unwrap();
}

#[test]
fn impostor_ist_vorausgewaehlt() {
    assert_eq!(Room::new("TEST", clock()).selected_game(), GameType::Impostor);
}

// ---- Kicken ------------------------------------------------------------

#[test]
fn host_kann_in_der_lobby_kicken() {
    let mut room = werwolf_lobby(&["A", "B", "C"]);
    room.kick(&id("p1"), &id("p2")).expect("darf kicken");
    let names: Vec<&str> = room.players().map(werwolf::game::Player::name).collect();
    assert_eq!(names, ["A", "C"]);
}

#[test]
fn nur_der_host_kann_kicken() {
    let mut room = werwolf_lobby(&["A", "B", "C"]);
    assert_error(room.kick(&id("p2"), &id("p3")), "error.room.hostOnly");
}

#[test]
fn host_kann_sich_nicht_selbst_kicken() {
    let mut room = werwolf_lobby(&["A", "B"]);
    assert_error(room.kick(&id("p1"), &id("p1")), "error.room.kickSelf");
}

#[test]
fn im_laufenden_spiel_wird_nicht_gekickt() {
    let mut room = started_werwolf(&["A", "B", "C", "D"]);
    assert_error(room.kick(&id("p1"), &id("p2")), "error.room.lobbyOnly");
}

#[test]
fn gekickte_koennen_mit_dem_code_wieder_rein() {
    let mut room = werwolf_lobby(&["A", "B"]);
    room.kick(&id("p1"), &id("p2")).expect("darf kicken");
    room.add_player("B").expect("Name wieder frei");
    assert_eq!(room.players().len(), 2);
}

// ---- Spielerlimit ------------------------------------------------------

#[test]
fn limit_ist_anfangs_sieben() {
    let mut room = Room::new("TEST", clock());
    room.add_player("A").expect("passt");
    assert_eq!(room.view_for(&id("p1")).expect("Ansicht").player_limit.value, 7);
    for name in ["B", "C", "D", "E", "F", "G"] {
        room.add_player(name).expect("passt");
    }
    assert_error(room.add_player("H"), "error.room.full");
}

#[test]
fn volle_raeume_nehmen_niemanden_mehr_auf() {
    let mut room = werwolf_lobby(&["A", "B", "C"]);
    room.set_player_limit(&id("p1"), 3).expect("erlaubt");
    assert_error(room.add_player("D"), "error.room.full");
}

#[test]
fn limit_nicht_unter_aktueller_spielerzahl() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D"]);
    assert_eq!(room.view_for(&id("p1")).expect("Ansicht").player_limit.min, 4);
    assert_error(room.set_player_limit(&id("p1"), 3), "error.room.playerLimit");
}

#[test]
fn limit_bleibt_im_erlaubten_bereich() {
    let mut room = werwolf_lobby(&["A"]);
    let min = i32::try_from(MIN_PLAYER_LIMIT).expect("passt");
    let max = i32::try_from(MAX_PLAYERS).expect("passt");
    assert_error(room.set_player_limit(&id("p1"), min - 1), "error.room.playerLimit");
    assert_error(room.set_player_limit(&id("p1"), max + 1), "error.room.playerLimit");
    assert_error(room.set_player_limit(&id("p1"), -1), "error.room.playerLimit");
    room.set_player_limit(&id("p1"), min).expect("erlaubt");
    assert_eq!(room.player_limit(), MIN_PLAYER_LIMIT);
}

#[test]
fn nur_der_host_setzt_das_limit() {
    let mut room = werwolf_lobby(&["A", "B"]);
    assert_error(room.set_player_limit(&id("p2"), 5), "error.room.hostOnly");
}

#[test]
fn nur_spielleitung_darf_spiel_waehlen() {
    let mut room = werwolf_lobby(&["A", "B"]);
    assert_error(room.select_game(&id("p2"), GameType::Impostor), "error.room.hostOnly");
    room.select_game(&id("p1"), GameType::Impostor).expect("Host darf");
    assert_eq!(room.selected_game(), GameType::Impostor);
}

#[test]
fn spielwechsel_setzt_bereit_zurueck() {
    let mut room = werwolf_lobby(&["A", "B"]);
    all_ready(&mut room);
    room.select_game(&id("p1"), GameType::Impostor).expect("Host darf");
    assert_all_ready(&room, false);
}

#[test]
fn gleiches_spiel_nochmal_waehlen_setzt_bereit_nicht_zurueck() {
    let mut room = werwolf_lobby(&["A", "B"]);
    all_ready(&mut room);
    room.select_game(&id("p1"), GameType::Werwolf).expect("Host darf");
    assert_all_ready(&room, true);
}

#[test]
fn ansicht_zeigt_start_hinweis() {
    let mut room = werwolf_lobby(&["A", "B", "C"]);
    let view = room.view_for(&id("p1")).expect("Ansicht");
    assert!(!view.can_start);
    assert_eq!(
        view.start_hint.as_deref(),
        Some("Noch 1 Spieler, dann kann es losgehen.")
    );
    room.add_player("D").expect("passt");
    room.set_ready(&id("p1"), true).expect("Lobby");
    assert_eq!(
        room.view_for(&id("p1")).expect("Ansicht").start_hint.as_deref(),
        Some("Warte, bis alle bereit sind (1 von 4).")
    );
    all_ready(&mut room);
    let view = room.view_for(&id("p2")).expect("Ansicht");
    assert!(view.can_start);
    assert_eq!(view.start_hint, None);
}

#[test]
fn offline_spieler_blockieren_den_start_nicht() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D"]);
    room.set_connected(&id("p4"), false);
    for player in ["p1", "p2", "p3"] {
        room.set_ready(&id(player), true).expect("Lobby");
    }
    room.start(&id("p1"), &mut rng(1)).expect("startet");
    assert_eq!(room.phase(), Phase::Night);
}

// ---- Start -------------------------------------------------------------

#[test]
fn zu_wenige_spieler_koennen_nicht_starten() {
    let mut room = werwolf_lobby(&["A", "B", "C"]);
    all_ready(&mut room);
    assert_error(room.start(&id("p1"), &mut rng(1)), "hint.missingPlayers");
    assert_eq!(room.phase(), Phase::Lobby);
}

#[test]
fn ohne_bereit_kann_nicht_gestartet_werden() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D"]);
    room.set_ready(&id("p1"), true).expect("Lobby");
    assert_error(room.start(&id("p1"), &mut rng(1)), "hint.waitForReady");
}

#[test]
fn nur_spielleitung_darf_starten() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D"]);
    all_ready(&mut room);
    assert_error(room.start(&id("p2"), &mut rng(1)), "error.room.hostOnly");
}

#[test]
fn start_setzt_bereit_zurueck() {
    assert_all_ready(&started_werwolf(&["A", "B", "C", "D"]), false);
}

#[test]
fn im_laufenden_spiel_gibt_es_kein_bereit() {
    let mut room = started_werwolf(&["A", "B", "C", "D"]);
    assert_error(room.set_ready(&id("p2"), true), "error.room.roundRunning");
}

#[test]
fn im_laufenden_spiel_kann_man_das_spiel_nicht_wechseln() {
    let mut room = started_werwolf(&["A", "B", "C", "D"]);
    assert_error(room.select_game(&id("p1"), GameType::Impostor), "error.room.lobbyOnly");
}

// ---- Werwolf -----------------------------------------------------------

#[test]
fn rollenverteilung_passt_zur_spielerzahl() {
    let seer = words(&[roles::SEER]);
    let cards = |players| role_distribution::cards_for(players, None, &seer).expect("passt");
    for (players, werewolves) in [(4, 1), (7, 1), (8, 2), (12, 3)] {
        assert_eq!(count(&cards(players), roles::WEREWOLF), werewolves);
    }
    for players in GameType::Werwolf.min_players()..=MAX_PLAYERS {
        assert_eq!(cards(players).len(), players);
        assert_eq!(count(&cards(players), roles::SEER), 1);
    }
}

#[test]
fn standard_ist_automatisch_mit_seherin() {
    let room = werwolf_lobby(&["A", "B", "C", "D"]);
    let settings = room.view_for(&id("p2")).expect("Ansicht").werwolf_settings;
    assert_eq!(settings.werewolf_count, None);
    assert_eq!(settings.effective_werewolf_count, 1);
    assert_eq!(settings.selected_roles, words(&[roles::SEER]));
    assert!(!settings.host_is_game_master);
}

#[test]
fn start_verteilt_rollen_und_beginnt_mit_nacht() {
    let room = started_werwolf(&["A", "B", "C", "D", "E", "F", "G", "H"]);
    assert_eq!(room.phase(), Phase::Night);
    assert_eq!(room.round(), 1);
    assert_eq!(count(&dealt_roles(&room), roles::WEREWOLF), 2);
}

#[test]
fn ansicht_verraet_keine_fremden_rollen() {
    let room = started_werwolf(&["A", "B", "C", "D", "E", "F", "G", "H"]);
    let game = werwolf_game(&room);
    for player in ids(&room) {
        let view = room.view_for(&player).expect("Ansicht");
        assert!(view.impostor.is_none());
        let werwolf = view.werwolf.expect("Werwolf läuft");
        assert!(werwolf.overview.is_none(), "Nur die Spielleitung sieht alle Rollen");
        let role = game.role_of(&player).expect("Rolle");
        assert_eq!(werwolf.role.expect("eigene Karte").id, role.id);
        let expected = usize::from(role.wolf_pack);
        assert_eq!(werwolf.known_wolves.len(), expected, "Nur Werwölfe kennen Werwölfe");
    }
}

#[test]
fn gewaehlte_rollen_kommen_ins_spiel() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D", "E", "F"]);
    room.configure_werwolf(&id("p1"), Some(2), Some(&words(&["JAEGER", "HEXE"])), false)
        .expect("gültig");
    start(&mut room, 1);
    let cards = dealt_roles(&room);
    assert_eq!(count(&cards, roles::WEREWOLF), 2);
    assert_eq!(count(&cards, "HEXE"), 1);
    assert_eq!(count(&cards, "JAEGER"), 1);
    assert_eq!(count(&cards, roles::SEER), 0);
    assert_eq!(count(&cards, roles::VILLAGER), 2);
    assert!(werwolf_game(&room).leftover().is_empty());
    // Reihenfolge wie in der Rollenliste, egal wie sie geschickt wurde
    let settings = room.view_for(&id("p1")).expect("Ansicht").werwolf_settings;
    assert_eq!(settings.selected_roles, words(&["HEXE", "JAEGER"]));
}

#[test]
fn zu_viele_rollen_blockieren_den_start() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D"]);
    let selected = words(&[roles::SEER, "HEXE", "JAEGER"]);
    room.configure_werwolf(&id("p1"), Some(2), Some(&selected), false)
        .expect("gültig");
    all_ready(&mut room);
    assert_eq!(
        room.view_for(&id("p1")).expect("Ansicht").start_hint.as_deref(),
        Some("Zu viele Rollen: 5 Rollen für 4 Spieler. Nimm Rollen raus oder weniger Werwölfe.")
    );
    assert_error(room.start(&id("p1"), &mut rng(1)), "hint.werwolf.tooManyRoles");
}

#[test]
fn falsche_rollenauswahl_wird_abgelehnt() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D"]);
    let host = id("p1");
    for unknown in ["QUATSCH", roles::VILLAGER] {
        assert_error(
            room.configure_werwolf(&host, None, Some(&words(&[unknown])), false),
            "error.werwolf.roleNotSelectable",
        );
    }
    assert_error(
        room.configure_werwolf(&host, Some(0), Some(&[]), false),
        "error.werwolf.count",
    );
    assert_error(
        room.configure_werwolf(&host, None, None, false),
        "error.werwolf.noRoles",
    );
    assert_error(
        room.configure_werwolf(&id("p2"), None, Some(&[]), false),
        "error.room.hostOnly",
    );
}

type Change = fn(&mut Room, &str) -> GameResult;

/// Alle Einstellungen der Spiele, jeweils mit erlaubten Werten.
const SETTINGS: [(&str, Change); 13] = [
    ("Impostor", |r, p| r.configure_impostor(&id(p), true, "", "")),
    ("Impostor-Optionen", |r, p| {
        r.set_impostor_options(&id(p), 1, true, true, ImpostorWordDistance::Pair)
    }),
    ("Impostor-Kategorien", |r, p| {
        r.set_impostor_categories(&id(p), &words(&["places"]))
    }),
    ("Werwolf", |r, p| r.configure_werwolf(&id(p), None, Some(&[]), false)),
    ("Tabu", |r, p| r.configure_tabu(&id(p), 60, true, 2, 30)),
    ("Tabu-Kategorien", |r, p| {
        r.set_tabu_categories(&id(p), &words(&["valorant"]))
    }),
    ("Teams", |r, p| r.choose_team(&id(p), Some(&id("p3")), 0)),
    ("Nobody is Perfect", |r, p| r.configure_nobody_is_perfect(&id(p), 5)),
    ("Quiz-Duell", |r, p| r.configure_quiz_duel(&id(p), 5)),
    ("Quiz-Kategorien", |r, p| {
        r.set_quiz_duel_categories(&id(p), &words(&["rivers"]))
    }),
    ("Buzzer", |r, p| r.configure_buzzer(&id(p), true)),
    ("Geo-Bingo", |r, p| r.configure_geo_bingo(&id(p), 10, 3)),
    ("Geo-Bingo-Begriffe", |r, p| r.set_geo_bingo_motifs(&id(p), &[])),
];

fn error_key(result: GameResult) -> Option<String> {
    result.err().map(|error| error.key().to_owned())
}

#[test]
fn einstellungen_aendert_nur_der_host_und_nur_in_der_lobby() {
    for (name, change) in SETTINGS {
        let mut room = werwolf_lobby(&["A", "B", "C", "D"]);
        assert_eq!(
            error_key(change(&mut room, "p2")).as_deref(),
            Some("error.room.hostOnly"),
            "{name}"
        );
        assert_eq!(error_key(change(&mut room, "p1")), None, "{name}");

        let mut running = started_werwolf(&["A", "B", "C", "D"]);
        assert_eq!(
            error_key(change(&mut running, "p1")).as_deref(),
            Some("error.room.lobbyOnly"),
            "{name}"
        );
    }
}

#[test]
fn nur_der_host_steuert_den_ablauf() {
    let guest = id("p2");
    let mut room = started_werwolf(&["A", "B", "C", "D"]);
    assert_error(room.next_phase(&guest), "error.room.hostOnly");
    assert_error(room.start_voting(&guest), "error.room.hostOnly");
    assert_error(room.next_round(&guest, &mut rng(1)), "error.room.hostOnly");
    assert_error(room.back_to_lobby(&guest), "error.room.hostOnly");
    assert_eq!(room.phase(), Phase::Night);
}

#[test]
fn ein_laufendes_spiel_startet_nicht_noch_einmal() {
    let mut room = started_werwolf(&["A", "B", "C", "D"]);
    assert_error(room.start(&id("p1"), &mut rng(1)), "error.room.alreadyStarted");
}

#[test]
fn dieb_sieht_die_zwei_uebrigen_karten() {
    let thief = words(&[roles::THIEF]);
    assert_eq!(role_distribution::cards_for(4, None, &thief).expect("passt").len(), 6);
    for seed in 0..30 {
        let mut room = werwolf_lobby(&["A", "B", "C", "D", "E"]);
        room.configure_werwolf(&id("p1"), None, Some(&thief), false)
            .expect("gültig");
        start(&mut room, seed);
        let game = werwolf_game(&room);
        assert_eq!(game.leftover().len(), 2);
        for player in ids(&room) {
            let view = room.view_for(&player).expect("Ansicht").werwolf.expect("läuft");
            let is_thief = game.role_of(&player).expect("Rolle").id == roles::THIEF;
            assert_eq!(view.leftover_roles.len(), if is_thief { 2 } else { 0 });
        }
    }
}

#[test]
fn guenstling_kennt_das_rudel_aber_das_rudel_nicht_ihn() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D", "E", "F"]);
    room.configure_werwolf(&id("p1"), Some(1), Some(&words(&["URWOLF", "GUENSTLING"])), false)
        .expect("gültig");
    start(&mut room, 9);
    let game = werwolf_game(&room);
    for player in ids(&room) {
        let role = game.role_of(&player).expect("Rolle");
        let known = room
            .view_for(&player)
            .expect("Ansicht")
            .werwolf
            .expect("läuft")
            .known_wolves;
        let expected = match (role.id.as_str(), role.wolf_pack) {
            ("GUENSTLING", _) => 2,
            // Werwolf und Urwolf kennen sich, den Günstling nicht
            (_, true) => 1,
            _ => 0,
        };
        assert_eq!(known.len(), expected, "{}", role.id);
    }
}

#[test]
fn spielleitung_sieht_alle_rollen_und_spielt_nicht_mit() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D", "E"]);
    room.configure_werwolf(&id("p1"), None, Some(&words(&[roles::SEER])), true)
        .expect("gültig");
    start(&mut room, 4);
    let host = room.view_for(&id("p1")).expect("Ansicht").werwolf.expect("läuft");
    assert!(host.game_master);
    assert!(host.role.is_none());
    let overview = host.overview.expect("Übersicht");
    assert_eq!(overview.len(), 4);
    assert!(overview.iter().all(|a| a.player_id != id("p1")));
    assert!(werwolf_game(&room).role_of(&id("p1")).is_none());
}

#[test]
fn spielleitung_braucht_einen_spieler_mehr() {
    let mut room = werwolf_lobby(&["A", "B", "C", "D"]);
    room.configure_werwolf(&id("p1"), None, Some(&words(&[roles::SEER])), true)
        .expect("gültig");
    all_ready(&mut room);
    assert_eq!(
        room.view_for(&id("p1")).expect("Ansicht").start_hint.as_deref(),
        Some("Noch 1 Spieler (ohne Spielleitung), dann kann es losgehen.")
    );
}

#[test]
fn rollendatei_ist_vollstaendig() {
    let german: Vec<&str> = roles::special(Language::De).map(|r| r.id.as_str()).collect();
    for language in Language::ALL {
        let special: Vec<&Role> = roles::special(language).collect();
        assert_eq!(special.len(), 19);
        assert_eq!(special.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), german);
        for role in special {
            assert!(!role.name.trim().is_empty());
            assert!(!role.description.trim().is_empty());
            let original = roles::by_id(&role.id, Language::De).expect("bekannt");
            assert_eq!(role.team, original.team);
            assert_eq!(role.wolf_pack, original.wolf_pack, "{}", role.id);
            assert_eq!(role.sees_wolf_pack, original.sees_wolf_pack, "{}", role.id);
            assert_ne!(roles::team_name(&role.team, language), role.team, "Team fehlt");
        }
    }
}

#[test]
fn phasen_wechseln_und_runden_zaehlen_hoch() {
    let mut room = started_werwolf(&["A", "B", "C", "D"]);
    room.next_phase(&id("p1")).expect("Host");
    assert_eq!(room.phase(), Phase::Day);
    room.next_phase(&id("p1")).expect("Host");
    assert_eq!(room.phase(), Phase::Night);
    assert_eq!(room.round(), 2);
}

#[test]
fn zurueck_in_die_lobby_beendet_das_spiel() {
    let mut room = started_werwolf(&["A", "B", "C", "D"]);
    room.back_to_lobby(&id("p1")).expect("Host");
    assert_eq!(room.phase(), Phase::Lobby);
    assert!(room.game().is_none());
    assert!(room.view_for(&id("p1")).expect("Ansicht").werwolf.is_none());
}

#[test]
fn nach_zwei_minuten_offline_ist_der_platz_bei_der_rueckkehr_in_die_lobby_weg() {
    let clock = clock();
    let mut room = room_with(&clock, &["A", "B", "C", "D"]);
    start(&mut room, 1);
    room.set_connected(&id("p4"), false);
    clock.advance(seconds(120));
    room.set_connected(&id("p3"), false);
    room.back_to_lobby(&id("p1")).expect("Host");
    assert_eq!(ids(&room), [id("p1"), id("p2"), id("p3")]);
}

#[test]
fn wer_das_spiel_absichtlich_verlaesst_haelt_keinen_platz() {
    let mut room = started_werwolf(&["A", "B", "C", "D"]);
    room.leave(&id("p4")).expect("im Raum");
    room.back_to_lobby(&id("p1")).expect("Host");
    assert_eq!(room.players().len(), 3);
}

#[test]
fn wer_erst_in_der_lobby_offline_geht_behaelt_seinen_platz_wie_bisher() {
    let clock = clock();
    let mut room = room_with(&clock, &["A", "B", "C", "D"]);
    start(&mut room, 1);
    room.back_to_lobby(&id("p1")).expect("Host");
    room.set_connected(&id("p4"), false);
    clock.advance(seconds(600));
    assert!(!room.expire_absences());
    assert_eq!(room.players().len(), 4);
}

#[test]
fn freigehaltene_plaetze_enden_nicht_mitten_im_naechsten_spiel() {
    let clock = clock();
    let mut room = room_with(&clock, &["A", "B", "C", "D"]);
    start(&mut room, 1);
    room.set_connected(&id("p4"), false);
    room.back_to_lobby(&id("p1")).expect("Host");
    start(&mut room, 2);
    clock.advance(seconds(120));
    assert!(!room.expire_absences());
    assert_eq!(room.players().len(), 4);
}

// ---- Raum --------------------------------------------------------------

#[test]
fn wenn_spielleitung_geht_uebernimmt_der_naechste() {
    let mut room = werwolf_lobby(&["A", "B"]);
    room.leave(&id("p1")).expect("im Raum");
    assert_eq!(room.host_id(), Some(&id("p2")));
    assert_eq!(room.players().len(), 1);
}

#[test]
fn wieder_einsteigen_per_secret() {
    let room = werwolf_lobby(&["A"]);
    let secret = room.players().next().expect("A").secret().to_owned();
    assert_eq!(
        room.find_by_secret(&secret).map(werwolf::game::Player::id),
        Some(&id("p1"))
    );
    assert!(room.find_by_secret("falsch").is_none());
}

#[test]
fn raumcodes_sind_vier_zeichen_und_findbar() {
    let mut registry = registry(usize::MAX);
    let code = registry.create_room(None).expect("frei").code().as_str().to_owned();
    assert_eq!(code.len(), 4);
    registry.require(&format!(" {} ", code.to_lowercase())).unwrap();
}

#[test]
fn alte_raeume_werden_aufgeraeumt() {
    let clock = clock();
    let mut registry = RoomRegistry::new(
        Arc::<ManualClock>::clone(&clock),
        &mut rng(7),
        RoomSettings::default(),
        10,
    );
    registry.create_room(None).expect("frei");
    clock.advance(seconds(7 * 60 * 60));
    assert_eq!(registry.remove_idle_rooms(seconds(6 * 60 * 60)), 1);
    assert!(registry.is_empty());
}
