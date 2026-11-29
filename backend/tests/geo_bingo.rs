mod common;

use std::collections::HashSet;
use std::sync::Arc;

use common::*;
use werwolf::clock::ManualClock;
use werwolf::game::{
    Decision, GameType, GeoBingoOptions, GeoBingoView, Phase, Room, RoomSettings, Spot, StreetViewBudget,
    StreetViewSource, VOTE_TIME,
};

const THREE: [&str; 3] = ["Anna", "Ben", "Cem"];

fn game_clock() -> Arc<ManualClock> {
    clock_at("2026-11-26T18:00:00Z")
}

fn spot() -> Spot {
    Spot::new("123456", 0.5, 0.5, 0.0).expect("gültig")
}

fn google_spot() -> Spot {
    Spot::new("AF1QipN_abc-123XYZ", 0.5, 0.5, 1.0).expect("gültig")
}

fn lobby(clock: &Arc<ManualClock>, settings: RoomSettings) -> Room {
    let mut room = room_with_settings(clock, &THREE, settings);
    room.select_game(&id("p1"), GameType::GeoBingo).expect("wählbar");
    room
}

/// p1 (Anna) ist Host und spielt mit, dazu p2 und p3.
fn started_at(clock: &Arc<ManualClock>) -> Room {
    let mut room = lobby(clock, RoomSettings::default());
    start(&mut room, 1);
    room
}

fn started() -> Room {
    started_at(&game_clock())
}

fn view(room: &Room, player: &str) -> GeoBingoView {
    room.view_for(&id(player)).expect("Ansicht").geo_bingo.expect("läuft")
}

fn fields_of(room: &Room, player: &str) -> Vec<usize> {
    view(room, "p1")
        .scores
        .into_iter()
        .find(|s| s.player_id == id(player))
        .expect("Punktestand")
        .fields
}

fn claim(room: &mut Room, player: &str, field: i32) {
    room.claim_geo_bingo_field(&id(player), field, spot()).expect("Meldung");
}

fn first_claim(room: &Room) -> String {
    view(room, "p1").claims[0].id.clone()
}

fn vote(room: &mut Room, player: &str, claim: &str, accept: bool) {
    room.vote_geo_bingo(&id(player), claim, accept).expect("Stimme");
}

/// p1 meldet das Feld, p2 und p3 stimmen zu.
fn confirm(room: &mut Room, field: i32) {
    claim(room, "p1", field);
    let open = first_claim(room);
    vote(room, "p2", &open, true);
    vote(room, "p3", &open, true);
}

fn decision(field: usize, accepted: bool) -> Decision {
    Decision {
        player_id: id("p1"),
        field,
        accepted,
    }
}

fn unique(board: &[String]) -> usize {
    board.iter().collect::<HashSet<_>>().len()
}

#[test]
fn startet_mit_neun_motiven_und_ort() {
    let room = started();
    let view = view(&room, "p2");
    assert_eq!(room.phase(), Phase::GeoBingo);
    assert_eq!(view.board.len(), 9);
    assert_eq!(unique(&view.board), 9);
    assert!(!view.place.is_empty());
    assert_eq!(view.remaining_ms, 10 * 60 * 1000);
}

#[test]
fn zustimmung_aller_markiert_das_feld() {
    let mut room = started();
    confirm(&mut room, 4);
    assert_eq!(fields_of(&room, "p1"), [4]);
    assert!(view(&room, "p1").claims.is_empty());
    assert_eq!(view(&room, "p1").decisions[0], decision(4, true));
}

#[test]
fn mehrheit_dagegen_lehnt_ab() {
    let mut room = started();
    claim(&mut room, "p1", 0);
    let open = first_claim(&room);
    vote(&mut room, "p2", &open, false);
    vote(&mut room, "p3", &open, false);
    assert!(fields_of(&room, "p1").is_empty());
    assert_eq!(view(&room, "p1").decisions[0], decision(0, false));
}

#[test]
fn gleichstand_zaehlt_als_treffer() {
    let mut room = started();
    claim(&mut room, "p1", 0);
    let open = first_claim(&room);
    vote(&mut room, "p2", &open, true);
    vote(&mut room, "p3", &open, false);
    assert_eq!(fields_of(&room, "p1"), [0]);
}

#[test]
fn andere_sehen_die_gemeldete_ansicht_und_ihre_stimme() {
    let mut room = started();
    let reported = Spot::new("987", 0.25, 0.75, 1.5).expect("gültig");
    room.claim_geo_bingo_field(&id("p1"), 2, reported).expect("Meldung");
    let claim = view(&room, "p2").claims.remove(0);
    assert_eq!(claim.image_id, "987");
    assert!((claim.x - 0.25).abs() < f64::EPSILON);
    assert!((claim.zoom - 1.5).abs() < f64::EPSILON);
    assert_eq!(claim.your_vote, None);
    vote(&mut room, "p2", &claim.id, true);
    assert_eq!(view(&room, "p2").claims[0].your_vote, Some(true));
    assert_eq!(view(&room, "p3").claims[0].voted_ids, [id("p2")]);
}

#[test]
fn nach_ablauf_der_abstimmzeit_zaehlen_die_abgegebenen_stimmen() {
    let clock = game_clock();
    let mut room = started_at(&clock);
    claim(&mut room, "p1", 1);
    let open = first_claim(&room);
    vote(&mut room, "p2", &open, false);
    clock.advance(VOTE_TIME);
    assert!(room.expire_geo_bingo());
    assert!(fields_of(&room, "p1").is_empty());
}

#[test]
fn offline_spieler_blockieren_die_abstimmung_nicht() {
    let mut room = started();
    room.set_connected(&id("p3"), false);
    claim(&mut room, "p1", 1);
    let open = first_claim(&room);
    vote(&mut room, "p2", &open, true);
    assert_eq!(fields_of(&room, "p1"), [1]);
}

#[test]
fn volle_reihe_gewinnt() {
    let mut room = started();
    for field in [2, 4, 6] {
        confirm(&mut room, field);
    }
    let view = view(&room, "p2");
    assert_eq!(room.phase(), Phase::Result);
    assert_eq!(view.winner_ids, [id("p1")]);
    assert_eq!(view.winning_line, Some(vec![2, 4, 6]));
}

#[test]
fn nach_ablauf_der_spielzeit_gewinnt_wer_am_meisten_hat() {
    let clock = game_clock();
    let mut room = started_at(&clock);
    confirm(&mut room, 0);
    clock.advance(seconds(10 * 60));
    assert!(room.expire_geo_bingo());
    assert_eq!(room.phase(), Phase::Result);
    assert_eq!(view(&room, "p1").winner_ids, [id("p1")]);
    assert_eq!(view(&room, "p1").winning_line, None);
    assert_error(room.claim_geo_bingo_field(&id("p2"), 0, spot()), "error.gameOver");
}

#[test]
fn ohne_treffer_gewinnt_niemand() {
    let clock = game_clock();
    let mut room = started_at(&clock);
    clock.advance(seconds(10 * 60));
    room.expire_geo_bingo();
    assert!(view(&room, "p1").winner_ids.is_empty());
}

#[test]
fn nur_eine_offene_meldung_pro_spieler() {
    let mut room = started();
    claim(&mut room, "p1", 0);
    assert_error(
        room.claim_geo_bingo_field(&id("p1"), 1, spot()),
        "error.geoBingo.waitForVote",
    );
}

#[test]
fn ueber_den_eigenen_fund_stimmt_man_nicht_ab() {
    let mut room = started();
    claim(&mut room, "p1", 0);
    let open = first_claim(&room);
    assert_error(room.vote_geo_bingo(&id("p1"), &open, true), "error.geoBingo.ownClaim");
}

#[test]
fn ungueltige_meldungen_werden_abgelehnt() {
    let mut room = started();
    for field in [-1, 9] {
        assert_error(
            room.claim_geo_bingo_field(&id("p1"), field, spot()),
            "error.geoBingo.unknownField",
        );
    }
    let letters = Spot::new("abc", 0.5, 0.5, 0.0).expect("gültige Ansicht");
    assert_error(
        room.claim_geo_bingo_field(&id("p1"), 0, letters),
        "error.geoBingo.unknownImage",
    );
    assert_error(Spot::new("1", 1.5, 0.5, 0.0), "error.geoBingo.invalidView");
    assert_error(Spot::new("1", f64::NAN, 0.5, 0.0), "error.geoBingo.invalidView");
    confirm(&mut room, 0);
    assert_error(
        room.claim_geo_bingo_field(&id("p1"), 0, spot()),
        "error.geoBingo.fieldTaken",
    );
}

#[test]
fn spielzeit_ist_einstellbar() {
    let mut room = room_with(&game_clock(), &["Anna"]);
    let host = id("p1");
    room.select_game(&host, GameType::GeoBingo).expect("wählbar");
    room.configure_geo_bingo(&host, 5, 3).expect("gültig");
    assert_eq!(room.view_for(&host).expect("Ansicht").geo_bingo_settings.minutes, 5);
    for minutes in [4, 31] {
        assert_error(room.configure_geo_bingo(&host, minutes, 3), "error.geoBingo.minutes");
    }
}

// ---- Kartengröße und eigene Begriffe ----

/// Wie [`started`], vorher stellt der Host Größe und eigene Begriffe ein.
fn started_with(size: i32, motifs: &[&str]) -> Room {
    let mut room = lobby(&game_clock(), RoomSettings::default());
    room.configure_geo_bingo(&id("p1"), 10, size).expect("gültig");
    room.set_geo_bingo_motifs(&id("p1"), &words(motifs)).expect("gültig");
    start(&mut room, 1);
    room
}

#[test]
fn kartengroesse_ist_einstellbar() {
    let board = view(&started_with(5, &[]), "p1").board;
    assert_eq!(board.len(), 25);
    assert_eq!(unique(&board), 25);
    for size in [2, 7] {
        assert_error(GeoBingoOptions::new(10, size, &[]), "error.geoBingo.size");
    }
}

#[test]
fn sechs_mal_sechs_reicht_die_standardliste() {
    assert_eq!(view(&started_with(6, &[]), "p1").board.len(), 36);
}

#[test]
fn vier_mal_vier_gewinnt_mit_voller_spalte() {
    let mut room = started_with(4, &[]);
    for field in [1, 5, 9] {
        confirm(&mut room, field);
    }
    assert_eq!(room.phase(), Phase::GeoBingo);
    confirm(&mut room, 13);
    assert_eq!(view(&room, "p1").winning_line, Some(vec![1, 5, 9, 13]));
}

#[test]
fn eigene_begriffe_kommen_auf_die_karte_der_rest_wird_aufgefuellt() {
    let own = ["Roter Briefkasten", "Möwe", "Brunnen"];
    let board = view(&started_with(3, &own), "p1").board;
    assert_eq!(board.len(), 9);
    assert!(words(&own).iter().all(|motif| board.contains(motif)));
    // „Brunnen“ steht auch in der Standardliste, darf aber nur einmal auf die Karte
    assert_eq!(unique(&board), 9);
}

#[test]
fn mehr_eigene_begriffe_als_felder_werden_zufaellig_ausgewaehlt() {
    let own = ["A1", "A2", "A3", "A4", "A5", "A6", "A7", "A8", "A9", "A10"];
    let board = view(&started_with(3, &own), "p1").board;
    assert!(board.iter().all(|motif| words(&own).contains(motif)));
}

#[test]
fn eigene_begriffe_werden_geprueft() {
    let mut room = room_with(&game_clock(), &["Anna"]);
    let host = id("p1");
    room.select_game(&host, GameType::GeoBingo).expect("wählbar");
    room.set_geo_bingo_motifs(&host, &words(&["  Möwe ", "", "Kirchturm"]))
        .expect("gültig");
    let motifs = room.view_for(&host).expect("Ansicht").geo_bingo_settings.motifs;
    assert_eq!(motifs, words(&["Möwe", "Kirchturm"]));
    assert_error(
        room.set_geo_bingo_motifs(&host, &words(&["Möwe", "möwe"])),
        "error.geoBingo.motifTwice",
    );
    assert_error(
        room.set_geo_bingo_motifs(&host, &["x".repeat(31)]),
        "error.geoBingo.motifTooLong",
    );
    let too_many: Vec<String> = (0..37).map(|i| format!("B{i}")).collect();
    assert_error(
        room.set_geo_bingo_motifs(&host, &too_many),
        "error.geoBingo.tooManyMotifs",
    );
}

#[test]
fn gesperrtes_spiel_laesst_sich_nicht_waehlen() {
    let settings = RoomSettings {
        locked_games: [GameType::GeoBingo].into(),
        ..RoomSettings::default()
    };
    let mut room = room_with_settings(&game_clock(), &["Anna"], settings);
    let error = room.select_game(&id("p1"), GameType::GeoBingo).expect_err("gesperrt");
    assert_eq!(error.to_string(), "Geo-Bingo ist bald verfügbar.");
    assert_eq!(room.selected_game(), GameType::Impostor);
    let view = room.view_for(&id("p1")).expect("Ansicht");
    let option = view
        .games
        .iter()
        .find(|g| g.game == GameType::GeoBingo)
        .expect("in der Liste");
    assert!(option.locked);
}

fn next_round(clock: &Arc<ManualClock>, room: &mut Room) {
    clock.advance(seconds(10 * 60));
    room.expire_geo_bingo();
    all_ready(room);
    room.next_round(&id("p1"), &mut rng(1)).expect("nächste Runde");
}

#[test]
fn neue_runde_hat_neuen_ort() {
    let clock = game_clock();
    let mut room = started_at(&clock);
    let first = view(&room, "p1").place;
    next_round(&clock, &mut room);
    assert_eq!(room.round(), 2);
    assert_ne!(view(&room, "p1").place, first);
}

// ---- Straßenbilder: Google mit Tageslimit, sonst Mapillary ----

fn budget(clock: &Arc<ManualClock>, limit: u32) -> Arc<StreetViewBudget> {
    Arc::new(StreetViewBudget::new(Arc::<ManualClock>::clone(clock), limit))
}

/// Wie [`started`], aber mit einem gemeinsamen Tageslimit für Google.
fn started_with_budget(clock: &Arc<ManualClock>, budget: &Arc<StreetViewBudget>) -> Room {
    let settings = RoomSettings {
        street_view_budget: Arc::clone(budget),
        ..RoomSettings::default()
    };
    let mut room = lobby(clock, settings);
    start(&mut room, 1);
    room
}

#[test]
fn ohne_limit_kommen_die_bilder_von_mapillary() {
    assert_eq!(view(&started(), "p1").source, StreetViewSource::Mapillary);
}

#[test]
fn mit_limit_kommen_die_bilder_von_google() {
    let clock = game_clock();
    let budget = budget(&clock, 10);
    let mut room = started_with_budget(&clock, &budget);
    assert_eq!(view(&room, "p1").source, StreetViewSource::Google);
    assert_eq!(budget.used_today(), 3);
    room.claim_geo_bingo_field(&id("p1"), 0, google_spot())
        .expect("Meldung");
    assert_eq!(view(&room, "p2").claims[0].image_id, "AF1QipN_abc-123XYZ");
    assert_error(
        room.claim_geo_bingo_field(&id("p2"), 0, spot()),
        "error.geoBingo.unknownImage",
    );
}

#[test]
fn jeder_spieler_zaehlt_pro_raum_nur_einmal() {
    let clock = game_clock();
    let budget = budget(&clock, 10);
    let mut room = started_with_budget(&clock, &budget);
    next_round(&clock, &mut room);
    assert_eq!(view(&room, "p1").source, StreetViewSource::Google);
    assert_eq!(budget.used_today(), 3);
}

#[test]
fn reicht_das_limit_nicht_fuer_alle_laeuft_die_runde_mit_mapillary() {
    let clock = game_clock();
    let budget = budget(&clock, 2);
    let mut room = started_with_budget(&clock, &budget);
    assert_eq!(view(&room, "p1").source, StreetViewSource::Mapillary);
    assert_eq!(budget.used_today(), 0);
    claim(&mut room, "p1", 0);
}

#[test]
fn limit_gilt_fuer_alle_raeume_und_startet_nach_mitternacht_neu() {
    let clock = game_clock();
    let budget = budget(&clock, 4);
    let source = || view(&started_with_budget(&clock, &budget), "p1").source;
    assert_eq!(source(), StreetViewSource::Google);
    assert_eq!(source(), StreetViewSource::Mapillary);
    // 18:00 UTC ist 10:00 in Kalifornien, 14 Stunden später beginnt dort Googles neuer Tag
    clock.advance(seconds(14 * 60 * 60));
    assert_eq!(source(), StreetViewSource::Google);
    assert_eq!(budget.used_today(), 3);
}
