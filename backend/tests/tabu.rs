mod common;

use std::collections::HashSet;
use std::sync::Arc;

use common::*;
use werwolf::clock::ManualClock;
use werwolf::game::{CardResult, Game, GameType, Outcome, Phase, PlayerId, Room, TabuGame, TabuView, cards};
use werwolf::i18n::Language;

fn lobby_at(clock: &Arc<ManualClock>, names: &[&str]) -> Room {
    let mut room = room_with(clock, names);
    room.select_game(&id("p1"), GameType::Tabu).expect("wählbar");
    room
}

fn lobby(names: &[&str]) -> Room {
    lobby_at(&clock(), names)
}

fn started_at(clock: &Arc<ManualClock>, target_score: i32, names: &[&str]) -> Room {
    let mut room = lobby_at(clock, names);
    room.configure_tabu(&id("p1"), 60, true, 2, target_score).expect("Host");
    start(&mut room, 5);
    room
}

fn started(target_score: i32, names: &[&str]) -> Room {
    started_at(&clock(), target_score, names)
}

fn game(room: &Room) -> &TabuGame {
    match room.game() {
        Some(Game::Tabu(game)) => game,
        other => panic!("kein Tabu: {other:?}"),
    }
}

fn explainer(room: &Room) -> PlayerId {
    game(room).explainer().clone()
}

fn watcher(room: &Room) -> PlayerId {
    game(room).watcher().clone()
}

fn word(room: &Room) -> &'static str {
    &game(room).card().expect("Karte liegt").word
}

fn view(room: &Room, player: &str) -> TabuView {
    room.view_for(&id(player)).expect("Ansicht").tabu.expect("Tabu läuft")
}

fn start_turn(room: &mut Room) {
    let explainer = explainer(room);
    room.start_turn(&explainer).expect("Zug startet");
}

fn correct(room: &mut Room) {
    let explainer = explainer(room);
    room.word_correct(&explainer).expect("richtig");
}

fn running_turn(names: &[&str]) -> Room {
    let mut room = started(30, names);
    start_turn(&mut room);
    room
}

const FOUR: [&str; 4] = ["A", "B", "C", "D"];
const SIX: [&str; 6] = ["A", "B", "C", "D", "E", "F"];

// ---- Lobby -------------------------------------------------------------

#[test]
fn standard_einstellungen() {
    let settings = lobby(&["A"]).view_for(&id("p1")).expect("Ansicht").tabu_settings;
    assert_eq!(settings.turn_seconds, 60);
    assert!(settings.auto_teams);
    assert_eq!(settings.team_count, 2);
    assert_eq!(settings.target_score, 30);
}

#[test]
fn jedes_team_braucht_zwei_spieler() {
    let mut room = lobby(&["A", "B", "C"]);
    all_ready(&mut room);
    assert_eq!(
        room.view_for(&id("p1")).expect("Ansicht").start_hint.as_deref(),
        Some("Noch 1 Spieler, dann kann es losgehen.")
    );
    let mut five = lobby(&["A", "B", "C", "D", "E"]);
    five.configure_tabu(&id("p1"), 60, true, 3, 30).expect("Host");
    all_ready(&mut five);
    assert_eq!(
        five.view_for(&id("p1")).expect("Ansicht").start_hint.as_deref(),
        Some("Für 3 Teams braucht es mindestens 6 Spieler.")
    );
}

#[test]
fn einstellungen_haben_grenzen() {
    let mut room = lobby(&["A", "B"]);
    let host = id("p1");
    assert_error(room.configure_tabu(&host, 20, true, 2, 30), "error.tabu.turnSeconds");
    assert_error(room.configure_tabu(&host, 60, true, 5, 30), "error.tabu.teamCount");
    assert_error(room.configure_tabu(&host, 60, true, 2, 5), "error.tabu.targetScore");
    assert_error(room.configure_tabu(&id("p2"), 60, true, 2, 30), "error.room.hostOnly");
}

#[test]
fn automatische_teams_sind_gleich_gross() {
    let room = started(30, &["A", "B", "C", "D", "E"]);
    let sizes: Vec<usize> = view(&room, "p1").teams.iter().map(|t| t.player_ids.len()).collect();
    assert_eq!(sizes, [3, 2]);
}

#[test]
fn selbst_gewaehlte_teams() {
    let mut room = lobby(&FOUR);
    let host = id("p1");
    room.configure_tabu(&host, 60, false, 2, 30).expect("Host");
    all_ready(&mut room);
    let hint = |room: &Room| room.view_for(&id("p1")).expect("Ansicht").start_hint;
    assert_eq!(hint(&room).as_deref(), Some("4 Spieler haben noch kein Team gewählt."));
    for player in ["p1", "p2", "p3"] {
        room.choose_team(&id(player), None, 0).expect("wählbar");
    }
    room.choose_team(&host, Some(&id("p4")), 0).expect("Host verschiebt");
    assert_eq!(hint(&room).as_deref(), Some("Jedes Team braucht mindestens 2 Spieler."));
    room.choose_team(&id("p3"), None, 1).expect("wählbar");
    room.choose_team(&host, Some(&id("p4")), 1).expect("Host verschiebt");
    assert_eq!(hint(&room), None);
    let expected = vec![vec![id("p1"), id("p2")], vec![id("p3"), id("p4")]];
    assert_eq!(room.view_for(&id("p2")).expect("Ansicht").tabu_settings.teams, expected);
    room.start(&host, &mut rng(1)).expect("startet");
    let teams: Vec<Vec<PlayerId>> = view(&room, "p1").teams.into_iter().map(|t| t.player_ids).collect();
    assert_eq!(teams, expected);
}

#[test]
fn nur_der_host_verschiebt_andere() {
    let mut room = lobby(&FOUR);
    room.configure_tabu(&id("p1"), 60, false, 2, 30).expect("Host");
    assert_error(room.choose_team(&id("p2"), Some(&id("p3")), 0), "error.room.hostOnly");
    for team in [-1, 2] {
        assert_error(room.choose_team(&id("p2"), None, team), "error.tabu.unknownTeam");
    }
}

#[test]
fn weniger_teams_loescht_ungueltige_wahl() {
    let mut room = lobby(&SIX);
    room.configure_tabu(&id("p1"), 60, false, 3, 30).expect("Host");
    room.choose_team(&id("p2"), None, 2).expect("wählbar");
    room.configure_tabu(&id("p1"), 60, false, 2, 30).expect("Host");
    let teams = room.view_for(&id("p1")).expect("Ansicht").tabu_settings.teams;
    assert_eq!(teams, vec![Vec::<PlayerId>::new(), Vec::new()]);
}

// ---- Zug ---------------------------------------------------------------

#[test]
fn nur_der_erklaerer_startet_den_zug() {
    let clock = clock();
    let mut room = started_at(&clock, 30, &FOUR);
    assert_eq!(room.phase(), Phase::TurnReady);
    let someone_else = ids(&room)
        .into_iter()
        .find(|p| *p != explainer(&room) && *p != id("p1"))
        .expect("jemand anderes");
    assert_error(room.start_turn(&someone_else), "error.tabu.explainerStarts");
    start_turn(&mut room);
    assert_eq!(room.phase(), Phase::Turn);
    assert_eq!(view(&room, "p1").remaining_ms, 60_000);
    clock.advance(seconds(45));
    let explainer = explainer(&room);
    assert_error(room.start_turn(&explainer), "error.tabu.cannotStartTurn");
    assert_eq!(view(&room, "p1").remaining_ms, 15_000);
}

#[test]
fn erklaerer_und_aufpasser_sind_aus_verschiedenen_teams() {
    let room = started(30, &SIX);
    let game = game(&room);
    let view = view(&room, "p1");
    assert!(view.teams[game.current_team()].player_ids.contains(game.explainer()));
    assert!(view.teams[game.watcher_team()].player_ids.contains(game.watcher()));
    assert_ne!(game.current_team(), game.watcher_team());
}

#[test]
fn karte_sehen_nur_erklaerer_und_aufpasser() {
    let room = running_turn(&SIX);
    for player in ids(&room) {
        let card = view(&room, player.as_str()).card;
        let allowed = player == explainer(&room) || player == watcher(&room);
        assert_eq!(card.is_some(), allowed, "{player}");
        if let Some(card) = card {
            assert_eq!(card.forbidden.len(), 5);
        }
    }
}

#[test]
fn richtig_gibt_dem_eigenen_team_einen_punkt() {
    let mut room = running_turn(&FOUR);
    let first = word(&room);
    correct(&mut room);
    let team = game(&room).current_team();
    assert_eq!(game(&room).score(team), 1);
    assert_eq!(game(&room).score(game(&room).watcher_team()), 0);
    assert_ne!(word(&room), first);
    assert_eq!(
        view(&room, "p1").turn_results,
        [CardResult {
            word: first.to_owned(),
            outcome: Outcome::Correct,
            scoring_team: Some(team),
        }]
    );
}

fn expect_discarded(room: &Room, first: &str, outcome: Outcome) {
    assert_ne!(word(room), first);
    assert_eq!(game(room).score(0), 0);
    assert_eq!(game(room).score(1), 0);
    assert_eq!(
        view(room, "p1").turn_results,
        [CardResult {
            word: first.to_owned(),
            outcome,
            scoring_team: None,
        }]
    );
}

#[test]
fn ueberspringen_zieht_neue_karte_ohne_punkt() {
    let mut room = running_turn(&FOUR);
    let first = word(&room);
    let explainer = explainer(&room);
    let watcher = watcher(&room);
    assert_error(room.word_skip(&watcher), "error.tabu.onlyExplainerSkip");
    room.word_skip(&explainer).expect("überspringen");
    expect_discarded(&room, first, Outcome::Skipped);
}

#[test]
fn buzzer_zieht_neue_karte_ohne_punkt() {
    let mut room = running_turn(&FOUR);
    let first = word(&room);
    let watcher = watcher(&room);
    room.buzz(&watcher).expect("buzzern");
    expect_discarded(&room, first, Outcome::Buzzed);
}

#[test]
fn ein_skript_kann_den_zug_nicht_endlos_aufblaehen() {
    let mut room = running_turn(&["A", "B", "C", "D"]);
    let player = explainer(&room);
    for _ in 0..1000 {
        room.word_skip(&player).expect("überspringen");
    }
    assert_eq!(view(&room, "p1").turn_results.len(), 200);
    // Punkte stehen trotzdem alle drin, sonst nähme ein Abbruch sie nicht zurück
    correct(&mut room);
    let team = game(&room).current_team();
    room.cancel_turn(&player).expect("abbrechen");
    assert_eq!(game(&room).score(team), 0);
}

#[test]
fn nur_der_aufpasser_hat_den_buzzer() {
    let mut room = running_turn(&FOUR);
    let (explainer, watcher) = (explainer(&room), watcher(&room));
    assert_error(room.buzz(&explainer), "error.tabu.onlyWatcherBuzzes");
    assert_error(room.word_correct(&watcher), "error.tabu.onlyExplainerCorrect");
}

#[test]
fn nach_ablauf_der_zeit_ist_das_naechste_team_dran() {
    let clock = clock();
    let mut room = started_at(&clock, 30, &FOUR);
    start_turn(&mut room);
    correct(&mut room);
    assert!(!room.expire_tabu_turn());
    clock.advance(seconds(60));
    assert!(room.expire_tabu_turn());
    assert_eq!(room.phase(), Phase::TurnReady);
    assert_eq!(game(&room).current_team(), 1);
    assert_eq!(game(&room).watcher_team(), 0);
    assert!(game(&room).card().is_none());
    let view = view(&room, "p1");
    assert_eq!(view.last_turn.len(), 1);
    assert!(view.turn_results.is_empty());
}

#[test]
fn zu_spaet_gedrueckt_zaehlt_nicht() {
    let clock = clock();
    let mut room = started_at(&clock, 30, &FOUR);
    start_turn(&mut room);
    let explainer = explainer(&room);
    let team = game(&room).current_team();
    clock.advance(seconds(61));
    room.word_correct(&explainer).expect("wird still ignoriert");
    assert_eq!(game(&room).score(team), 0);
    assert_eq!(room.phase(), Phase::TurnReady);
}

#[test]
fn erklaerer_und_aufpasser_wechseln_reihum() {
    let clock = clock();
    let mut room = started_at(&clock, 30, &SIX);
    let mut explainers_of_team_0 = HashSet::new();
    let mut watchers_of_team_1 = HashSet::new();
    for _ in 0..6 {
        if game(&room).current_team() == 0 {
            explainers_of_team_0.insert(explainer(&room));
            watchers_of_team_1.insert(watcher(&room));
        }
        start_turn(&mut room);
        clock.advance(seconds(60));
        room.expire_tabu_turn();
    }
    assert_eq!(explainers_of_team_0.len(), 3, "Jeder in Team 0 hat einmal erklärt");
    assert_eq!(watchers_of_team_1.len(), 3, "Jeder in Team 1 hat einmal aufgepasst");
}

#[test]
fn host_kann_den_zug_starten_wenn_der_erklaerer_offline_ist() {
    let mut room = started(30, &FOUR);
    room.start_turn(&id("p1")).expect("Host darf");
    assert_eq!(room.phase(), Phase::Turn);
}

#[test]
fn abgebrochener_zug_nimmt_nur_seine_eigenen_punkte_zurueck() {
    let clock = clock();
    let mut room = started_at(&clock, 30, &FOUR);
    for _ in 0..2 {
        start_turn(&mut room);
        correct(&mut room);
        clock.advance(seconds(60));
        assert!(room.expire_tabu_turn());
    }
    let explainer = explainer(&room);
    let round = game(&room).round();
    start_turn(&mut room);
    correct(&mut room);
    room.cancel_turn(&explainer).expect("abbrechen");

    assert_eq!(room.phase(), Phase::TurnReady);
    assert_eq!([game(&room).score(0), game(&room).score(1)], [1, 1]);
    assert_eq!(game(&room).explainer(), &explainer);
    assert_eq!(game(&room).round(), round);
    assert!(game(&room).card().is_none());
    assert!(room.tabu_turn_ends_at().is_none());
    let view = view(&room, "p1");
    assert!(view.turn_results.is_empty());
    assert_eq!(view.last_turn.len(), 1);
}

#[test]
fn nur_erklaerer_und_host_brechen_den_zug_ab() {
    let mut room = running_turn(&FOUR);
    let host = id("p1");
    let someone_else = ids(&room)
        .into_iter()
        .find(|p| *p != explainer(&room) && *p != host)
        .expect("jemand anderes");
    assert_error(room.cancel_turn(&someone_else), "error.tabu.onlyExplainerCancels");
    room.cancel_turn(&host).expect("Host darf");
    assert_error(room.cancel_turn(&host), "error.tabu.noTurn");
}

#[test]
fn zu_spaet_abgebrochen_behaelt_die_punkte() {
    let clock = clock();
    let mut room = started_at(&clock, 30, &FOUR);
    start_turn(&mut room);
    correct(&mut room);
    clock.advance(seconds(61));
    room.cancel_turn(&id("p1")).expect("wird still ignoriert");
    assert_eq!(game(&room).score(0), 1);
    assert_eq!(game(&room).current_team(), 1);
}

// ---- Spielende ---------------------------------------------------------

fn won_game() -> Room {
    let mut room = started(10, &FOUR);
    start_turn(&mut room);
    for _ in 0..10 {
        correct(&mut room);
    }
    room
}

#[test]
fn sieg() {
    let mut room = won_game();
    assert_eq!(room.phase(), Phase::Result);
    let team = game(&room).current_team();
    assert_eq!(game(&room).winner_team(), Some(team));
    let view = view(&room, "p2");
    assert_eq!(view.winner_team, Some(team));
    assert_eq!(view.last_turn.len(), 10);
    let explainer = explainer(&room);
    assert_error(room.word_correct(&explainer), "error.tabu.noTurn");
}

#[test]
fn nochmal_startet_ein_neues_spiel() {
    let mut room = won_game();
    assert_error(room.next_round(&id("p1"), &mut rng(2)), "hint.waitForReady");
    all_ready(&mut room);
    room.next_round(&id("p1"), &mut rng(2)).expect("neues Spiel");
    assert_eq!(room.phase(), Phase::TurnReady);
    assert_eq!(game(&room).winner_team(), None);
    assert_eq!(game(&room).score(0), 0);
}

// ---- Karten ------------------------------------------------------------

#[test]
fn karten_sind_vollstaendig() {
    for language in Language::ALL {
        let all = cards::all(language);
        assert!(all.len() >= 400, "{} Karten", all.len());
        let unique: HashSet<&str> = all.iter().map(|c| c.word.as_str()).collect();
        assert_eq!(unique.len(), all.len(), "Keine doppelten Begriffe");
        for card in all {
            assert_eq!(card.forbidden.len(), 5, "{}", card.word);
        }
    }
}

#[test]
fn keine_karte_kommt_doppelt_bis_alle_dran_waren() {
    let mut room = started(100, &FOUR);
    start_turn(&mut room);
    let mut seen = HashSet::new();
    // Abwechselnd richtig und überspringen, damit keiner die 100 Punkte erreicht
    for i in 0..150 {
        assert!(seen.insert(word(&room)), "Doppelt: {}", word(&room));
        if i % 2 == 0 {
            correct(&mut room);
        } else {
            let explainer = explainer(&room);
            room.word_skip(&explainer).expect("überspringen");
        }
    }
}

// ---- Kategorien --------------------------------------------------------

/// Valorant muss man bewusst anhaken, wie bei Impostor.
#[test]
fn anfangs_sind_alle_kategorien_ausser_valorant_gewaehlt() {
    let settings = lobby(&FOUR).view_for(&id("p1")).expect("Ansicht").tabu_settings;
    let mut expected = cards::category_ids();
    expected.retain(|id| id != "valorant");
    assert_eq!(settings.selected_categories, expected);
    assert_eq!(settings.all_categories, cards::category_ids());
    assert_eq!(settings.category_names, cards::category_names(Language::De));
}

#[test]
fn nur_karten_aus_gewaehlten_kategorien() {
    let mut room = lobby(&FOUR);
    room.set_tabu_categories(&id("p1"), &["valorant".to_owned()])
        .expect("Host");
    room.configure_tabu(&id("p1"), 60, true, 2, 100).expect("Host");
    start(&mut room, 5);
    start_turn(&mut room);
    let valorant: HashSet<&str> = cards::cards_in(Language::De, &["valorant".to_owned()])
        .iter()
        .map(|c| c.word.as_str())
        .collect();
    for _ in 0..40 {
        assert!(valorant.contains(word(&room)), "{}", word(&room));
        let explainer = explainer(&room);
        room.word_skip(&explainer).expect("überspringen");
    }
}

#[test]
fn tabu_braucht_mindestens_eine_bekannte_kategorie() {
    let mut room = lobby(&FOUR);
    assert_error(room.set_tabu_categories(&id("p1"), &[]), "error.tabu.noCategory");
    assert_error(
        room.set_tabu_categories(&id("p1"), &["gibtsnicht".to_owned()]),
        "error.tabu.unknownCategory",
    );
    assert_error(
        room.set_tabu_categories(&id("p2"), &["animals".to_owned()]),
        "error.room.hostOnly",
    );
}

#[test]
fn jede_tabu_kategorie_gibt_es_in_beiden_sprachen() {
    for category in cards::category_ids() {
        let ids = [category.clone()];
        let de = cards::cards_in(Language::De, &ids);
        assert!(!de.is_empty(), "{category} hat keine Karten");
        assert_eq!(de.len(), cards::cards_in(Language::En, &ids).len(), "{category}");
    }
    assert_eq!(cards::category_names(Language::En).len(), cards::category_ids().len());
}
