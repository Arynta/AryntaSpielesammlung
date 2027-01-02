//! Wer sitzt an welcher Verbindung? Der Hub nimmt die Nachrichten der Handys entgegen und schickt nach
//! jeder Änderung jedem Spieler im Raum seine eigene Ansicht. Er wartet nie auf das Netz: Gesendet wird in
//! eine begrenzte Warteschlange pro Verbindung.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use rand::rngs::StdRng;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use crate::clock::Clock;
use crate::config::Config;
use crate::error::{GameError, GameResult};
use crate::game::{GameType, Phase, PlayerId, Room, RoomCode, RoomRegistry, RoomSettings, Spot, StreetViewBudget};
use crate::i18n::{Language, Text};

use super::guard::{AddressBudget, ConnectionGuard, DailySendBudget};
use super::message::{Command, Envelope, ServerMessage};

/// Räume ohne Aktivität werden nach dieser Zeit gelöscht.
const MAX_ROOM_IDLE: Duration = Duration::from_hours(6);

/// Was an eine Verbindung geht.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outbound {
    Text(String),
    /// Die Verbindung wird wegen Missbrauchs geschlossen.
    CloseForAbuse,
}

/// Rahmen von WebSocket, TLS und TCP, geschätzt und lieber zu hoch.
const MESSAGE_OVERHEAD: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct ConnectionId(u64);

#[derive(Debug, Clone, Copy)]
pub(super) enum TimerKind {
    TabuTurn,
    GeoBingo,
    Absence,
}

/// Ein Weckruf, damit Züge und Abstimmungen pünktlich enden, auch wenn niemand etwas drückt.
#[derive(Debug)]
pub(super) struct Timer {
    room: RoomCode,
    kind: TimerKind,
    pub(super) at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Seat {
    room: RoomCode,
    player: PlayerId,
}

#[derive(Debug)]
struct Connection {
    /// `None`, sobald die Verbindung geschlossen wird. Danach zählt nichts mehr, was von ihr kommt.
    outbox: Option<mpsc::Sender<Outbound>>,
    /// Sprache des Handys, für Fehlermeldungen auch ohne Raum.
    language: Language,
    seat: Option<Seat>,
    /// Adresse des Handys, für die Limits pro Adresse. Fehlt, wenn der Proxy sie nicht nennt.
    address: Option<String>,
    guard: ConnectionGuard,
    /// Gesendete Bytes aller Verbindungen, die noch niemandem angerechnet sind.
    unbilled_bytes: Arc<AtomicU32>,
}

impl Connection {
    /// Wer nicht mitkommt, verliert die Verbindung. Die App baut sie neu auf und holt sich den Stand.
    fn push(&mut self, message: Outbound) {
        let Some(outbox) = &self.outbox else {
            return;
        };
        let size = match &message {
            Outbound::Text(text) => u32::try_from(text.len()).unwrap_or(u32::MAX),
            Outbound::CloseForAbuse => 0,
        };
        if let Err(error) = outbox.try_send(message) {
            debug!(%error, "Konnte Nachricht nicht senden, Verbindung wird geschlossen");
            self.outbox = None;
            return;
        }
        self.unbilled_bytes
            .fetch_add(size.saturating_add(MESSAGE_OVERHEAD), Ordering::Relaxed);
    }

    fn send(&mut self, message: &ServerMessage<'_>) {
        match serde_json::to_string(message) {
            Ok(json) => self.push(Outbound::Text(json)),
            Err(error) => warn!(%error, "Nachricht nicht serialisierbar"),
        }
    }

    fn send_error(&mut self, error: &GameError) {
        let message = error.message_in(self.language);
        self.send(&ServerMessage::Error {
            message,
            key: Some(error.key()),
        });
    }

    fn send_unexpected_error(&mut self) {
        let message = Text::new("error.unexpected").in_language(self.language);
        self.send(&ServerMessage::Error { message, key: None });
    }

    fn close_for_abuse(&mut self) {
        self.push(Outbound::CloseForAbuse);
        self.outbox = None;
    }
}

#[derive(Debug)]
pub(super) struct Hub {
    rooms: RoomRegistry,
    rng: StdRng,
    connections: HashMap<ConnectionId, Connection>,
    /// Aktuelle Verbindung eines Spielers.
    connection_by_seat: HashMap<Seat, ConnectionId>,
    next_connection: u64,
    max_messages_per_second: u32,
    max_unknown_codes: u32,
    max_connections: usize,
    max_connections_per_address: usize,
    code_guesses: AddressBudget,
    new_rooms: AddressBudget,
    sent_bytes: AddressBudget,
    daily_send_budget: DailySendBudget,
    unbilled_bytes: Arc<AtomicU32>,
}

impl Hub {
    pub(super) fn new(config: &Config, clock: Arc<dyn Clock>) -> Self {
        let mut rng = rand::make_rng::<StdRng>();
        let settings = RoomSettings {
            locked_games: config.locked_games.clone(),
            street_view_budget: Arc::new(StreetViewBudget::new(
                Arc::clone(&clock),
                config.street_view_daily_limit,
            )),
        };
        Self {
            daily_send_budget: DailySendBudget::new(Arc::clone(&clock), config.daily_send_limit_mb),
            rooms: RoomRegistry::new(clock, &mut rng, settings, config.max_rooms_per_address),
            rng,
            connections: HashMap::new(),
            connection_by_seat: HashMap::new(),
            next_connection: 0,
            max_messages_per_second: config.max_messages_per_second,
            max_unknown_codes: config.max_unknown_codes,
            max_connections: config.max_connections,
            max_connections_per_address: config.max_connections_per_address,
            code_guesses: AddressBudget::new(config.unknown_codes_per_address),
            new_rooms: AddressBudget::new(config.new_rooms_per_address),
            sent_bytes: AddressBudget::new(config.sent_bytes_per_address),
            unbilled_bytes: Arc::default(),
        }
    }

    /// `None`: Insgesamt oder von dieser Adresse sind schon zu viele Verbindungen offen.
    pub(super) fn connect(&mut self, address: Option<String>, outbox: mpsc::Sender<Outbound>) -> Option<ConnectionId> {
        let from_same_address = || self.connections.values().filter(|c| c.address == address).count();
        let too_many = self.connections.len() >= self.max_connections
            || (address.is_some() && from_same_address() >= self.max_connections_per_address);
        if too_many {
            return None;
        }
        let id = ConnectionId(self.next_connection);
        self.next_connection += 1;
        let guard = ConnectionGuard::new(self.max_messages_per_second, self.max_unknown_codes, Instant::now());
        self.connections.insert(
            id,
            Connection {
                outbox: Some(outbox),
                language: Language::default(),
                seat: None,
                address,
                guard,
                unbilled_bytes: Arc::clone(&self.unbilled_bytes),
            },
        );
        Some(id)
    }

    pub(super) fn disconnect(&mut self, id: ConnectionId) -> Option<Timer> {
        let seat = self.connections.remove(&id)?.seat?;
        // Nur offline markieren, wenn der Spieler nicht schon mit einer neuen Verbindung zurück ist
        if self.connection_by_seat.get(&seat) != Some(&id) {
            return None;
        }
        self.connection_by_seat.remove(&seat);
        self.rooms.get_mut(&seat.room)?.set_connected(&seat.player, false);
        self.broadcast(&seat.room);
        self.bill(None);
        self.absence_timer(&seat.room)
    }

    /// Rechnet alles, was seit dem letzten Mal gesendet wurde, dem Tageslimit und dem Verursacher an.
    fn bill(&mut self, address: Option<&str>) {
        let bytes = self.unbilled_bytes.swap(0, Ordering::Relaxed);
        self.daily_send_budget.spend(bytes);
        self.sent_bytes.spend(address, bytes, Instant::now());
    }

    /// Verarbeitet eine Nachricht und liefert die Weckrufe, die dafür nötig sind.
    pub(super) fn handle_text(&mut self, id: ConnectionId, raw: &str) -> Option<Timer> {
        let connection = self.connections.get_mut(&id).filter(|c| c.outbox.is_some())?;
        if !connection.guard.allow_message(Instant::now()) {
            warn!("Verbindung wegen zu vieler Nachrichten geschlossen");
            connection.close_for_abuse();
            return None;
        }
        let address = connection.address.clone();
        if self.sent_bytes.is_exhausted(address.as_deref(), Instant::now()) {
            warn!("Verbindung geschlossen, ihre Adresse hat zu viele Daten verursacht");
            // Kein Fehlertext: Die App verbindet neu und behält den Raum
            connection.outbox = None;
            return None;
        }
        let timer = self.answer(id, raw);
        self.bill(address.as_deref());
        timer
    }

    fn answer(&mut self, id: ConnectionId, raw: &str) -> Option<Timer> {
        let connection = self.connections.get_mut(&id)?;
        let parsed = serde_json::from_str::<Envelope>(raw).and_then(|envelope| {
            let command = match envelope.kind {
                Some(_) => serde_json::from_str(raw)?,
                None => Command::Unknown,
            };
            Ok((envelope, command))
        });
        let Ok((envelope, command)) = parsed else {
            // Weder Inhalt noch Fehlermeldung loggen: beides kann Spielernamen enthalten
            warn!(length = raw.len(), "Unlesbare Nachricht verworfen");
            connection.send_unexpected_error();
            return None;
        };
        if let Some(language) = &envelope.language {
            connection.language = Language::parse(Some(language));
        }
        let kind = envelope.kind.unwrap_or_default();
        match self.handle(id, command, &kind) {
            Ok(timer) => timer,
            Err(error) => {
                self.report(id, &error);
                None
            }
        }
    }

    /// Ein Weckruf ist fällig. Doppelte Weckrufe schaden nicht, weil sich dann nichts ändert.
    pub(super) fn expire(&mut self, timer: &Timer) -> Option<Timer> {
        let room = self.rooms.get_mut(&timer.room)?;
        let changed = match timer.kind {
            TimerKind::TabuTurn => room.expire_tabu_turn(),
            TimerKind::GeoBingo => room.expire_geo_bingo(),
            TimerKind::Absence => room.expire_absences(),
        };
        self.rooms.remove_if_empty(&timer.room);
        if changed {
            self.broadcast(&timer.room);
            self.bill(None);
        }
        match timer.kind {
            TimerKind::TabuTurn => None,
            // Auch ohne Änderung: War diese Abstimmung schon früher entschieden, braucht die nächste Frist
            // trotzdem einen Weckruf
            TimerKind::GeoBingo => self.geo_bingo_timer(&timer.room),
            TimerKind::Absence => self.absence_timer(&timer.room),
        }
    }

    pub(super) fn remove_idle_rooms(&mut self) {
        let removed = self.rooms.remove_idle_rooms(MAX_ROOM_IDLE);
        if removed > 0 {
            info!(removed, open = self.rooms.len(), "Alte Räume entfernt");
        }
        self.dismiss_from_closed_rooms();
        self.bill(None);
        let now = Instant::now();
        self.code_guesses.forget_full(now);
        self.new_rooms.forget_full(now);
        self.sent_bytes.forget_full(now);
    }

    /// Behielte eine Verbindung ihren Platz, säße sie später in einem fremden Raum, der denselben Code bekommt.
    fn dismiss_from_closed_rooms(&mut self) {
        let dismissed: Vec<ConnectionId> = self
            .connections
            .iter()
            .filter(|(_, c)| c.seat.as_ref().is_some_and(|seat| !self.rooms.contains(&seat.room)))
            .map(|(id, _)| *id)
            .collect();
        for id in dismissed {
            self.stand_up(id);
            self.send(id, &ServerMessage::Left);
        }
    }

    fn report(&mut self, id: ConnectionId, error: &GameError) {
        let Some(connection) = self.connections.get_mut(&id) else {
            return;
        };
        connection.send_error(error);
        if error.key() == "error.rooms.unknown" && !connection.guard.allow_unknown_code() {
            warn!("Verbindung wegen zu vieler unbekannter Raumcodes geschlossen");
            connection.close_for_abuse();
        }
    }

    #[expect(clippy::too_many_lines, reason = "eine Zeile pro Nachricht des Protokolls")]
    fn handle(&mut self, id: ConnectionId, command: Command, kind: &str) -> GameResult<Option<Timer>> {
        let missing = |key| GameError::new(key);
        let flag = |value: Option<bool>| value.unwrap_or(false);
        let is_free = matches!(command, Command::Ping | Command::Leave);
        if !is_free && self.daily_send_budget.is_exhausted() {
            return Err(GameError::new("error.dailyLimit"));
        }
        match command {
            Command::Ping => self.send(id, &ServerMessage::Pong),
            Command::Create { name } => self.create(id, name.as_deref().unwrap_or_default())?,
            Command::Join { code, name } => {
                let room = self.room_to_join(id, code.as_deref().unwrap_or_default())?;
                let code = room.code().clone();
                let player = room.add_player(name.as_deref().unwrap_or_default())?.id().clone();
                self.sit_down(id, Seat { room: code, player })?;
            }
            Command::Rejoin { code, secret } => {
                let code = code.unwrap_or_default();
                let seat = self
                    .seat_of(&code, &secret.unwrap_or_default())
                    .map_err(|error| self.failed_guess(id, error))?;
                self.require_room(&seat.room)?.set_connected(&seat.player, true);
                let code = seat.room.clone();
                self.sit_down(id, seat)?;
                return Ok(self.absence_timer(&code));
            }
            Command::Leave => return self.leave(id),
            Command::SetLanguage => {
                // Auf der Startseite gibt es noch keinen Raum, dann reicht die gemerkte Sprache
                if let Some(connection) = self.connections.get(&id).filter(|c| c.seat.is_some()) {
                    let language = connection.language;
                    self.with_room(id, |room, player| room.set_language(player, language))?;
                }
            }
            Command::SelectGame { game } => {
                let game: GameType = game.unwrap_or_default().parse()?;
                self.with_room(id, |room, player| room.select_game(player, game))?;
            }
            Command::SetReady { ready } => {
                self.with_room(id, |room, player| room.set_ready(player, flag(ready)))?;
            }
            Command::ConfigureImpostor {
                impostor_sees_category,
                custom_word,
                custom_impostor_word,
            } => self.with_room(id, |room, player| {
                let word = custom_word.unwrap_or_default();
                let impostor_word = custom_impostor_word.unwrap_or_default();
                room.configure_impostor(player, flag(impostor_sees_category), &word, &impostor_word)
            })?,
            Command::SetImpostorCategories { categories } => self.with_room(id, |room, player| {
                room.set_impostor_categories(player, &categories.unwrap_or_default())
            })?,
            Command::SetImpostorOptions {
                impostor_count,
                random_start_player,
                impostors_see_each_other,
                impostor_word_distance,
            } => {
                let count = impostor_count.ok_or_else(|| missing("error.impostor.countMissing"))?;
                let see_each_other = impostors_see_each_other.unwrap_or(true);
                let distance = impostor_word_distance.unwrap_or_default();
                self.with_room(id, |room, player| {
                    room.set_impostor_options(player, count, flag(random_start_player), see_each_other, distance)
                })?;
            }
            Command::ConfigureWerwolf {
                werewolf_count,
                roles,
                host_is_game_master,
            } => self.with_room(id, |room, player| {
                room.configure_werwolf(player, werewolf_count, roles.as_deref(), flag(host_is_game_master))
            })?,
            Command::ConfigureTabu {
                turn_seconds,
                auto_teams,
                team_count,
                target_score,
            } => {
                let (Some(seconds), Some(teams), Some(score)) = (turn_seconds, team_count, target_score) else {
                    return Err(missing("error.tabu.settingsMissing"));
                };
                self.with_room(id, |room, player| {
                    room.configure_tabu(player, seconds, flag(auto_teams), teams, score)
                })?;
            }
            Command::ChooseTeam { team, target_id } => {
                let team = team.ok_or_else(|| missing("error.tabu.teamMissing"))?;
                let target = target_id.map(PlayerId::from);
                self.with_room(id, |room, player| room.choose_team(player, target.as_ref(), team))?;
            }
            Command::StartTurn => {
                let code = self.with_room(id, |room, player| {
                    room.start_turn(player)?;
                    Ok(room.code().clone())
                })?;
                return Ok(self.tabu_timer(&code));
            }
            Command::WordCorrect { word } => self.with_card(id, word.as_deref(), Room::word_correct)?,
            Command::WordSkip { word } => self.with_card(id, word.as_deref(), Room::word_skip)?,
            Command::Buzz { word } => self.with_card(id, word.as_deref(), Room::buzz)?,
            Command::CancelTurn => self.with_room(id, Room::cancel_turn)?,
            Command::ConfigureNobodyIsPerfect { question_count } => {
                let count = question_count.ok_or_else(|| missing("error.nip.countMissing"))?;
                self.with_room(id, |room, player| room.configure_nobody_is_perfect(player, count))?;
            }
            Command::SubmitAnswer { answer } => self.with_room(id, |room, player| {
                room.submit_answer(player, &answer.unwrap_or_default())
            })?,
            Command::GuessAnswer { choice } => self.with_room(id, |room, player| {
                room.guess_answer(player, &choice.unwrap_or_default())
            })?,
            Command::ConfigureWavelength { clues_per_player } => {
                let count = clues_per_player.ok_or_else(|| missing("error.wavelength.countMissing"))?;
                self.with_room(id, |room, player| room.configure_wavelength(player, count))?;
            }
            Command::SubmitClue { clue } => {
                self.with_room(id, |room, player| room.submit_clue(player, &clue.unwrap_or_default()))?;
            }
            Command::TipPosition { position } => {
                let position = position.ok_or_else(|| missing("error.wavelength.unknownPosition"))?;
                self.with_room(id, |room, player| room.tip_position(player, position))?;
            }
            Command::SkipWaiting { phase, round } => self.with_step(id, phase, round, Room::skip_waiting)?,
            Command::NextQuestion { phase, round } => self.with_step(id, phase, round, Room::next_question)?,
            Command::ConfigureQuizDuel { question_count } => {
                let count = question_count.ok_or_else(|| missing("error.quiz.countMissing"))?;
                self.with_room(id, |room, player| room.configure_quiz_duel(player, count))?;
            }
            Command::SetQuizDuelCategories { categories } => self.with_room(id, |room, player| {
                room.set_quiz_duel_categories(player, &categories.unwrap_or_default())
            })?,
            Command::SetTabuCategories { categories } => self.with_room(id, |room, player| {
                room.set_tabu_categories(player, &categories.unwrap_or_default())
            })?,
            Command::ConfigureBuzzer { lockout } => {
                self.with_room(id, |room, player| room.configure_buzzer(player, flag(lockout)))?;
            }
            Command::PressBuzzer => self.with_room(id, Room::press_buzzer)?,
            Command::ReleaseBuzzer => self.with_room(id, Room::release_buzzer)?,
            Command::JudgeBuzzer { target_id, correct } => {
                let target = PlayerId::from(target_id.unwrap_or_default());
                self.with_room(id, |room, player| room.judge_buzzer(player, &target, flag(correct)))?;
            }
            Command::ConfigureGeoBingo { minutes, size } => {
                let (Some(minutes), Some(size)) = (minutes, size) else {
                    return Err(missing("error.geoBingo.optionsMissing"));
                };
                self.with_room(id, |room, player| room.configure_geo_bingo(player, minutes, size))?;
            }
            Command::SetGeoBingoMotifs { motifs } => {
                let motifs = motifs.ok_or_else(|| missing("error.geoBingo.motifsMissing"))?;
                self.with_room(id, |room, player| room.set_geo_bingo_motifs(player, &motifs))?;
            }
            Command::ClaimGeoBingoField {
                field,
                image_id,
                x,
                y,
                zoom,
            } => {
                let (Some(field), Some(x), Some(y), Some(zoom)) = (field, x, y, zoom) else {
                    return Err(missing("error.geoBingo.claimMissing"));
                };
                let spot = Spot::new(image_id.unwrap_or_default(), x, y, zoom)?;
                let code = self.with_room_always_broadcast(id, |room, player| {
                    room.claim_geo_bingo_field(player, field, spot)?;
                    Ok(room.code().clone())
                })?;
                return Ok(self.geo_bingo_timer(&code));
            }
            Command::VoteGeoBingo { claim_id, accept } => {
                let accept = accept.ok_or_else(|| missing("error.geoBingo.voteMissing"))?;
                self.with_room_always_broadcast(id, |room, player| {
                    room.vote_geo_bingo(player, &claim_id.unwrap_or_default(), accept)
                })?;
            }
            Command::SetPlayerLimit { player_limit } => {
                let limit = player_limit.ok_or_else(|| missing("error.room.playerLimitMissing"))?;
                self.with_room(id, |room, player| room.set_player_limit(player, limit))?;
            }
            Command::Kick { target_id } => self.kick(id, &PlayerId::from(target_id.unwrap_or_default()))?,
            Command::Start => return self.start_round(id, false),
            Command::NextPhase { phase, round } => self.with_step(id, phase, round, Room::next_phase)?,
            Command::SetAlive { target_id, alive } => {
                let target = PlayerId::from(target_id.unwrap_or_default());
                self.with_room(id, |room, player| room.set_alive(player, &target, flag(alive)))?;
            }
            Command::StartVoting => self.with_room(id, Room::start_voting)?,
            Command::Vote { target_id } => {
                let target = PlayerId::from(target_id.unwrap_or_default());
                self.with_room(id, |room, player| room.vote(player, &target))?;
            }
            Command::NextRound => return self.start_round(id, true),
            Command::BackToLobby => {
                let code = self.require_seat(id)?.room;
                self.with_room(id, Room::back_to_lobby)?;
                return Ok(self.absence_timer(&code));
            }
            Command::Unknown => return Err(Text::new("error.unknownAction").arg(kind).into()),
        }
        Ok(None)
    }

    fn create(&mut self, id: ConnectionId, name: &str) -> GameResult {
        let now = Instant::now();
        let address = self.connections.get(&id).and_then(|c| c.address.as_deref());
        if self.new_rooms.is_exhausted(address, now) {
            return Err(GameError::new("error.rooms.tooManyFromAddress"));
        }
        let room = self.rooms.create_room(address)?;
        let code = room.code().clone();
        match room.add_player(name).map(|player| player.id().clone()) {
            Ok(player) => {
                self.new_rooms.spend(address, 1, now);
                self.sit_down(id, Seat { room: code, player })
            }
            Err(error) => {
                self.rooms.remove_if_empty(&code);
                Err(error)
            }
        }
    }

    /// Wer zu oft danebenlag, erfährt eine Weile nicht mehr, ob es einen Raum gibt.
    fn room_to_join(&mut self, id: ConnectionId, typed_code: &str) -> GameResult<&mut Room> {
        let address = self.connections.get(&id).and_then(|c| c.address.as_deref());
        if self.code_guesses.is_exhausted(address, Instant::now()) {
            return Err(GameError::new("error.rooms.tooManyAttempts"));
        }
        if let Err(error) = self.rooms.require(typed_code) {
            return Err(self.failed_guess(id, error));
        }
        self.rooms.require(typed_code)
    }

    /// Der Platz, den ein Handy nach dem Neuladen mit seinem Geheimnis nachweist.
    fn seat_of(&mut self, typed_code: &str, secret: &str) -> GameResult<Seat> {
        let room = self.rooms.require(typed_code)?;
        let player = room
            .find_by_secret(secret)
            .ok_or_else(|| GameError::new("error.room.notInRoom"))?;
        Ok(Seat {
            room: room.code().clone(),
            player: player.id().clone(),
        })
    }

    fn failed_guess(&mut self, id: ConnectionId, error: GameError) -> GameError {
        let now = Instant::now();
        let address = self.connections.get(&id).and_then(|c| c.address.as_deref());
        if self.code_guesses.is_exhausted(address, now) {
            return GameError::new("error.rooms.tooManyAttempts");
        }
        self.code_guesses.spend(address, 1, now);
        error
    }

    fn leave(&mut self, id: ConnectionId) -> GameResult<Option<Timer>> {
        let seat = self.require_seat(id)?;
        self.require_room(&seat.room)?.leave(&seat.player)?;
        self.stand_up(id);
        self.send(id, &ServerMessage::Left);
        self.rooms.remove_if_empty(&seat.room);
        self.broadcast(&seat.room);
        Ok(self.absence_timer(&seat.room))
    }

    /// Meldet die Verbindung eines gekickten Spielers ab, damit sein Handy auf die Startseite geht.
    fn kick(&mut self, id: ConnectionId, target: &PlayerId) -> GameResult {
        let seat = self.require_seat(id)?;
        self.require_room(&seat.room)?.kick(&seat.player, target)?;
        let kicked = Seat {
            room: seat.room.clone(),
            player: target.clone(),
        };
        if let Some(&connection) = self.connection_by_seat.get(&kicked) {
            self.stand_up(connection);
            self.send(connection, &ServerMessage::Kicked);
        }
        self.broadcast(&seat.room);
        Ok(())
    }

    fn start_round(&mut self, id: ConnectionId, next: bool) -> GameResult<Option<Timer>> {
        let seat = self.require_seat(id)?;
        let room = self
            .rooms
            .get_mut(&seat.room)
            .ok_or_else(|| GameError::new("error.rooms.unknown"))?;
        if next {
            room.next_round(&seat.player, &mut self.rng)?;
        } else {
            room.start(&seat.player, &mut self.rng)?;
        }
        self.broadcast(&seat.room);
        Ok(self.geo_bingo_timer(&seat.room))
    }

    /// Führt eine Aktion im Raum der Verbindung aus und schickt allen den neuen Stand.
    fn with_room<T>(
        &mut self,
        id: ConnectionId,
        action: impl FnOnce(&mut Room, &PlayerId) -> GameResult<T>,
    ) -> GameResult<T> {
        let seat = self.require_seat(id)?;
        let result = action(self.require_room(&seat.room)?, &seat.player)?;
        self.broadcast(&seat.room);
        Ok(result)
    }

    /// Wie `with_room`, aber nur, solange noch die Phase und Runde läuft, die das Handy beim Tippen gezeigt hat.
    /// Sonst schaltete ein Doppeltipp gleich zweimal weiter.
    fn with_step(
        &mut self,
        id: ConnectionId,
        phase: Option<Phase>,
        round: Option<u32>,
        action: impl FnOnce(&mut Room, &PlayerId) -> GameResult,
    ) -> GameResult {
        self.with_room(id, |room, player| {
            let current =
                phase.is_none_or(|phase| phase == room.phase()) && round.is_none_or(|round| round == room.round());
            if current { action(room, player) } else { Ok(()) }
        })
    }

    /// Wie `with_room`, aber nur, solange noch die Tabu-Karte liegt, die das Handy beim Tippen gezeigt hat.
    fn with_card(
        &mut self,
        id: ConnectionId,
        word: Option<&str>,
        action: impl FnOnce(&mut Room, &PlayerId) -> GameResult,
    ) -> GameResult {
        self.with_room(id, |room, player| {
            let current = word.is_none_or(|word| room.tabu_word() == Some(word));
            if current { action(room, player) } else { Ok(()) }
        })
    }

    /// Wie `with_room`, schickt den Stand aber auch bei einem Fehler: Die Aktion arbeitet zuerst abgelaufene
    /// Fristen ab und kann den Raum so schon geändert haben.
    fn with_room_always_broadcast<T>(
        &mut self,
        id: ConnectionId,
        action: impl FnOnce(&mut Room, &PlayerId) -> GameResult<T>,
    ) -> GameResult<T> {
        let seat = self.require_seat(id)?;
        let result = action(self.require_room(&seat.room)?, &seat.player);
        self.broadcast(&seat.room);
        result
    }

    fn sit_down(&mut self, id: ConnectionId, seat: Seat) -> GameResult {
        self.leave_previous_seat(id, &seat);
        self.stand_up(id);
        let language = self.connections.get(&id).map(|c| c.language).unwrap_or_default();
        let room = self.require_room(&seat.room)?;
        room.set_language(&seat.player, language)?;
        let secret = room
            .players()
            .find(|p| p.id() == &seat.player)
            .map(|p| p.secret().to_owned())
            .ok_or_else(|| GameError::new("error.room.notInRoom"))?;
        if let Some(connection) = self.connections.get_mut(&id) {
            connection.seat = Some(seat.clone());
            connection.send(&ServerMessage::Joined {
                code: seat.room.as_str(),
                secret: &secret,
            });
        }
        let code = seat.room.clone();
        // Sonst könnte die alte Verbindung weiter für den Spieler handeln, auch nachdem er gekickt wurde
        if let Some(replaced) = self.connection_by_seat.insert(seat, id)
            && let Some(connection) = self.connections.get_mut(&replaced)
        {
            connection.seat = None;
            connection.send(&ServerMessage::Replaced);
        }
        self.broadcast(&code);
        Ok(())
    }

    /// Wechselt eine Verbindung auf einen anderen Platz, auch im selben Raum, gibt sie den alten auf. Sonst
    /// bliebe dort ein Spieler zurück, der als online gilt, nie bereit wird und den Raum nie leer werden lässt.
    fn leave_previous_seat(&mut self, id: ConnectionId, next: &Seat) {
        let Ok(previous) = self.require_seat(id) else {
            return;
        };
        if &previous == next {
            return;
        }
        let Some(room) = self.rooms.get_mut(&previous.room) else {
            return;
        };
        if let Err(error) = room.leave(&previous.player) {
            debug!(%error, "Spieler war schon nicht mehr im alten Raum");
        }
        self.stand_up(id);
        self.rooms.remove_if_empty(&previous.room);
        self.broadcast(&previous.room);
    }

    fn stand_up(&mut self, id: ConnectionId) {
        let Some(seat) = self.connections.get_mut(&id).and_then(|c| c.seat.take()) else {
            return;
        };
        if self.connection_by_seat.get(&seat) == Some(&id) {
            self.connection_by_seat.remove(&seat);
        }
    }

    fn require_seat(&self, id: ConnectionId) -> GameResult<Seat> {
        self.connections
            .get(&id)
            .and_then(|c| c.seat.clone())
            .ok_or_else(|| GameError::new("error.noRoom"))
    }

    fn require_room(&mut self, code: &RoomCode) -> GameResult<&mut Room> {
        self.rooms
            .get_mut(code)
            .ok_or_else(|| GameError::new("error.rooms.unknown"))
    }

    fn send(&mut self, id: ConnectionId, message: &ServerMessage<'_>) {
        if let Some(connection) = self.connections.get_mut(&id) {
            connection.send(message);
        }
    }

    /// Schickt jedem verbundenen Spieler im Raum seine persönliche Ansicht.
    fn broadcast(&mut self, code: &RoomCode) {
        let Some(room) = self.rooms.get_mut(code) else {
            return;
        };
        for player in room.players() {
            let seat = Seat {
                room: code.clone(),
                player: player.id().clone(),
            };
            let Some(connection) = self
                .connection_by_seat
                .get(&seat)
                .and_then(|id| self.connections.get_mut(id))
            else {
                continue;
            };
            match room.view_for(player.id()) {
                Ok(view) => connection.send(&ServerMessage::State { state: Box::new(view) }),
                Err(error) => warn!(%error, "Ansicht nicht erstellbar"),
            }
        }
    }

    fn tabu_timer(&mut self, code: &RoomCode) -> Option<Timer> {
        let at = self.rooms.get_mut(code)?.tabu_turn_ends_at()?;
        Some(Timer {
            room: code.clone(),
            kind: TimerKind::TabuTurn,
            at,
        })
    }

    fn geo_bingo_timer(&mut self, code: &RoomCode) -> Option<Timer> {
        let at = self.rooms.get_mut(code)?.geo_bingo_deadline()?;
        Some(Timer {
            room: code.clone(),
            kind: TimerKind::GeoBingo,
            at,
        })
    }

    fn absence_timer(&mut self, code: &RoomCode) -> Option<Timer> {
        let at = self.rooms.get_mut(code)?.absence_ends_at()?;
        Some(Timer {
            room: code.clone(),
            kind: TimerKind::Absence,
            at,
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use crate::clock::ManualClock;
    use crate::config::RateLimit;

    use super::*;

    struct Phone {
        id: ConnectionId,
        inbox: mpsc::Receiver<Outbound>,
    }

    impl Phone {
        fn new(hub: &mut Hub) -> Self {
            Self::from_address(hub, "1.1.1.1")
        }

        fn from_address(hub: &mut Hub, address: &str) -> Self {
            let (outbox, inbox) = mpsc::channel(256);
            Self {
                id: hub.connect(Some(address.to_owned()), outbox).expect("Platz frei"),
                inbox,
            }
        }

        fn send(&self, hub: &mut Hub, message: &Value) -> Option<Timer> {
            hub.handle_text(self.id, &message.to_string())
        }

        /// Alles, was seit dem letzten Lesen angekommen ist. Eine Sperre erscheint als `{"type": "closed"}`.
        fn received(&mut self) -> Vec<Value> {
            let mut messages = Vec::new();
            while let Ok(outbound) = self.inbox.try_recv() {
                messages.push(match outbound {
                    Outbound::Text(text) => serde_json::from_str(&text).expect("JSON"),
                    Outbound::CloseForAbuse => json!({"type": "closed"}),
                });
            }
            messages
        }

        /// Schickt eine Nachricht und liefert die letzte Antwort darauf.
        fn ask(&mut self, hub: &mut Hub, message: &Value) -> Value {
            self.received();
            self.send(hub, message);
            self.received().pop().unwrap_or_default()
        }

        /// Erstellt einen Raum und liefert, womit man wieder hineinkommt.
        fn create(&mut self, hub: &mut Hub) -> Value {
            self.send(hub, &json!({"type": "create", "name": "Anna"}));
            let joined = self.received().into_iter().find(|m| m["type"] == "joined");
            let joined = joined.expect("Raum erstellt");
            json!({"type": "rejoin", "code": joined["code"], "secret": joined["secret"]})
        }

        /// Die zuletzt empfangene Ansicht.
        fn latest_state(&mut self) -> Option<Value> {
            let mut latest = None;
            while let Ok(Outbound::Text(text)) = self.inbox.try_recv() {
                let message: Value = serde_json::from_str(&text).expect("JSON");
                if message["type"] == "state" {
                    latest = Some(message["state"].clone());
                }
            }
            latest
        }
    }

    /// Raum mit so vielen Spielern, wie `game` braucht, alle bereit. Der erste ist Host.
    fn ready_room(clock: &Arc<ManualClock>, game: &str, players: usize) -> (Hub, Vec<Phone>) {
        let mut config = Config::from_lookup(|_| None).expect("Vorgaben");
        config.locked_games.clear();
        config.max_messages_per_second = 1000;
        let mut hub = Hub::new(&config, Arc::<ManualClock>::clone(clock));
        let mut phones: Vec<Phone> = (0..players).map(|_| Phone::new(&mut hub)).collect();
        phones[0].send(&mut hub, &json!({"type": "create", "name": "p0"}));
        let code = phones[0].latest_state().expect("Raum")["code"].clone();
        for (i, phone) in phones.iter().enumerate().skip(1) {
            phone.send(
                &mut hub,
                &json!({"type": "join", "code": code, "name": format!("p{i}")}),
            );
        }
        phones[0].send(&mut hub, &json!({"type": "selectGame", "game": game}));
        for phone in &phones {
            phone.send(&mut hub, &json!({"type": "setReady", "ready": true}));
        }
        (hub, phones)
    }

    fn clock() -> Arc<ManualClock> {
        Arc::new(ManualClock::new("2026-11-29T18:00:00Z".parse().expect("Zeit")))
    }

    #[test]
    fn ein_doppeltipp_bei_werwolf_ueberspringt_keine_phase() {
        let (mut hub, mut phones) = ready_room(&clock(), "WERWOLF", 4);
        phones[0].send(&mut hub, &json!({"type": "start"}));
        let to_day = json!({"type": "nextPhase", "phase": "NIGHT", "round": 1});
        phones[0].send(&mut hub, &to_day);
        phones[0].send(&mut hub, &to_day);
        assert_eq!(phones[0].latest_state().expect("Stand")["phase"], "DAY");
        // Ältere Apps schicken nicht mit, was sie zeigen
        phones[0].send(&mut hub, &json!({"type": "nextPhase"}));
        assert_eq!(phones[0].latest_state().expect("Stand")["phase"], "NIGHT");
    }

    #[test]
    fn ein_doppeltipp_bei_tabu_trifft_nicht_die_naechste_karte() {
        for (button, role, score) in [
            ("wordCorrect", "explainerId", 1),
            ("wordSkip", "explainerId", 0),
            ("buzz", "watcherId", 0),
        ] {
            let (mut hub, mut phones) = ready_room(&clock(), "TABU", 4);
            phones[0].send(&mut hub, &json!({"type": "start"}));
            phones[0].send(&mut hub, &json!({"type": "startTurn"}));
            let states: Vec<Value> = phones.iter_mut().filter_map(Phone::latest_state).collect();
            let player = states
                .iter()
                .position(|state| state["you"]["id"] == state["tabu"][role])
                .expect("Rolle vergeben");
            let tap = json!({"type": button, "word": states[player]["tabu"]["card"]["word"]});
            phones[player].send(&mut hub, &tap);
            phones[player].send(&mut hub, &tap);
            let tabu = phones[player].latest_state().expect("Stand")["tabu"].take();
            assert_eq!(tabu["turnResults"].as_array().map(Vec::len), Some(1), "{button}");
            assert_eq!(tabu["teams"][0]["score"], score, "{button}");
        }
    }

    #[test]
    fn ein_doppeltipp_auf_nicht_laenger_warten_ueberspringt_nur_einen() {
        let (mut hub, mut phones) = ready_room(&clock(), "WAVELENGTH", 3);
        phones[0].send(&mut hub, &json!({"type": "start"}));
        let skip = json!({"type": "skipWaiting", "phase": "WRITING", "round": 1});
        phones[0].send(&mut hub, &skip);
        phones[0].send(&mut hub, &skip);
        assert_eq!(phones[0].latest_state().expect("Stand")["round"], 2);
    }

    #[test]
    fn der_weckruf_beendet_den_tabu_zug() {
        let clock = clock();
        let (mut hub, mut phones) = ready_room(&clock, "TABU", 4);
        phones[0].send(&mut hub, &json!({"type": "start"}));
        let timer = phones[0]
            .send(&mut hub, &json!({"type": "startTurn"}))
            .expect("Weckruf für das Zugende");
        assert_eq!(phones[0].latest_state().expect("Stand")["phase"], "TURN");
        assert!(hub.expire(&timer).is_none());
        assert!(phones[0].latest_state().is_none(), "zu früh ändert nichts");
        clock.advance(Duration::from_mins(1));
        assert!(hub.expire(&timer).is_none());
        assert_eq!(phones[0].latest_state().expect("Stand")["phase"], "TURN_READY");
    }

    #[test]
    fn der_weckruf_eines_abgebrochenen_zugs_beendet_nicht_den_naechsten() {
        let clock = clock();
        let (mut hub, mut phones) = ready_room(&clock, "TABU", 4);
        phones[0].send(&mut hub, &json!({"type": "start"}));
        let cancelled = phones[0]
            .send(&mut hub, &json!({"type": "startTurn"}))
            .expect("Weckruf für das Zugende");
        clock.advance(Duration::from_secs(10));
        phones[0].send(&mut hub, &json!({"type": "cancelTurn"}));
        assert_eq!(phones[0].latest_state().expect("Stand")["phase"], "TURN_READY");
        phones[0].send(&mut hub, &json!({"type": "startTurn"}));
        clock.advance(Duration::from_secs(50));
        assert!(hub.expire(&cancelled).is_none());
        assert_eq!(phones[0].latest_state().expect("Stand")["phase"], "TURN");
    }

    #[test]
    fn wer_bei_der_rueckkehr_in_die_lobby_kurz_kein_netz_hat_behaelt_seinen_platz() {
        let clock = clock();
        let (mut hub, mut phones) = ready_room(&clock, "IMPOSTOR", 4);
        let mut late = Phone::new(&mut hub);
        let code = phones[0].latest_state().expect("Stand")["code"].clone();
        late.send(&mut hub, &json!({"type": "join", "code": code, "name": "Lea"}));
        let joined = late.received().into_iter().find(|m| m["type"] == "joined");
        let secret = joined.expect("im Raum")["secret"].clone();
        late.send(&mut hub, &json!({"type": "setReady", "ready": true}));
        phones[0].send(&mut hub, &json!({"type": "start"}));
        assert_eq!(phones[0].latest_state().expect("Stand")["phase"], "WORD");

        hub.disconnect(phones[1].id);
        clock.advance(Duration::from_mins(1));
        hub.disconnect(late.id);
        let first = phones[0]
            .send(&mut hub, &json!({"type": "backToLobby"}))
            .expect("Weckruf für den ersten freien Platz");
        assert_eq!(player_count(&mut phones[0]), 5);

        clock.advance(Duration::from_mins(1));
        let second = hub.expire(&first).expect("Weckruf für den zweiten Platz");
        assert_eq!(player_count(&mut phones[0]), 4);

        let rejoin = json!({"type": "rejoin", "code": code, "secret": secret});
        assert_eq!(Phone::new(&mut hub).ask(&mut hub, &rejoin)["type"], "state");
        clock.advance(Duration::from_mins(1));
        assert!(hub.expire(&second).is_none());
        assert_eq!(player_count(&mut phones[0]), 4);
    }

    #[test]
    fn verliert_der_host_die_verbindung_weckt_der_server_den_nachfolger() {
        let clock = clock();
        let (mut hub, mut phones) = ready_room(&clock, "QUIZ_DUEL", 3);
        phones[0].send(&mut hub, &json!({"type": "start"}));
        let timer = hub.disconnect(phones[0].id).expect("Weckruf für den Host-Wechsel");
        assert_eq!(phones[1].latest_state().expect("Stand")["you"]["host"], false);
        clock.advance(Duration::from_mins(2));
        assert!(hub.expire(&timer).is_none());
        assert_eq!(phones[1].latest_state().expect("Stand")["you"]["host"], true);
        assert!(hub.disconnect(phones[2].id).is_none(), "nur beim Host nötig");
    }

    fn player_count(phone: &mut Phone) -> usize {
        let state = phone.latest_state().expect("Stand");
        state["players"].as_array().expect("Liste").len()
    }

    #[test]
    fn kategorien_kommen_nur_beim_gewaehlten_spiel_und_beschreibungen_nur_in_der_lobby() {
        let (mut hub, mut phones) = ready_room(&clock(), "TABU", 4);
        let lobby = phones[1].latest_state().expect("Lobby");
        let is_empty = |list: &Value| list.as_array().expect("Liste").is_empty();
        assert!(!is_empty(&lobby["tabuSettings"]["allCategories"]));
        assert!(is_empty(&lobby["quizDuelSettings"]["allCategories"]));
        assert!(is_empty(&lobby["impostorSettings"]["categoryNames"]));
        for option in lobby["games"].as_array().expect("Spiele") {
            assert_ne!(option["description"], "", "{}", option["type"]);
        }

        phones[0].send(&mut hub, &json!({"type": "start"}));
        let game = phones[1].latest_state().expect("Spiel");
        assert!(is_empty(&game["tabuSettings"]["allCategories"]));
        assert_eq!(game["games"].as_array().expect("Spiele").len(), 1);
        assert_eq!(game["games"][0]["description"], "");
        assert!(game.to_string().len() < 3000, "{} Bytes", game.to_string().len());
    }

    fn hub_with(clock: &Arc<ManualClock>, change: impl FnOnce(&mut Config)) -> Hub {
        let mut config = Config::from_lookup(|_| None).expect("Vorgaben");
        config.max_messages_per_second = 1000;
        change(&mut config);
        Hub::new(&config, Arc::<ManualClock>::clone(clock))
    }

    #[test]
    fn nach_dem_tageslimit_geht_es_erst_am_naechsten_tag_weiter() {
        let clock = clock();
        let mut hub = hub_with(&clock, |config| config.daily_send_limit_mb = 1);
        let mut anna = Phone::new(&mut hub);
        anna.create(&mut hub);
        let ready = json!({"type": "setReady", "ready": true});
        let messages = (0..1000)
            .take_while(|_| anna.ask(&mut hub, &ready)["type"] == "state")
            .count();
        assert!((200..900).contains(&messages), "{messages} Nachrichten");
        assert_eq!(anna.ask(&mut hub, &ready)["key"], "error.dailyLimit");

        let mut ben = Phone::from_address(&mut hub, "2.2.2.2");
        let create = json!({"type": "create", "name": "Ben"});
        assert_eq!(ben.ask(&mut hub, &create)["key"], "error.dailyLimit");
        assert_eq!(ben.ask(&mut hub, &json!({"type": "ping"}))["type"], "pong");

        clock.advance(Duration::from_hours(6));
        assert_eq!(ben.ask(&mut hub, &create)["type"], "state");
        assert_eq!(anna.ask(&mut hub, &ready)["type"], "state");
    }

    #[test]
    fn ein_skript_verbraucht_das_tageslimit_nicht_fuer_alle() {
        let mut hub = hub_with(&clock(), |config| {
            config.sent_bytes_per_address = RateLimit {
                limit: 100_000,
                refill: Duration::from_millis(1),
            };
        });
        let mut script = Phone::new(&mut hub);
        script.create(&mut hub);
        let ready = json!({"type": "setReady", "ready": true});
        let messages = (0..1000)
            .take_while(|_| script.ask(&mut hub, &ready)["type"] == "state")
            .count();
        assert!((20..100).contains(&messages), "{messages} Nachrichten");
        assert!(hub.connections[&script.id].outbox.is_none(), "Verbindung endet");

        let create = json!({"type": "create", "name": "Ben"});
        assert_eq!(
            Phone::from_address(&mut hub, "2.2.2.2").ask(&mut hub, &create)["type"],
            "state"
        );
    }

    fn claim() -> Value {
        json!({"type": "claimGeoBingoField", "field": 0, "imageId": "1", "x": 0.5, "y": 0.5, "zoom": 0})
    }

    fn vote_for_first_claim() -> Value {
        json!({"type": "voteGeoBingo", "claimId": "c1", "accept": true})
    }

    #[test]
    fn geo_bingo_plant_bis_zum_spielende() {
        let clock = clock();
        let (mut hub, mut phones) = ready_room(&clock, "GEO_BINGO", 2);
        let end = phones[0]
            .send(&mut hub, &json!({"type": "start"}))
            .expect("Weckruf für das Spielende");
        let vote = phones[0].send(&mut hub, &claim()).expect("Weckruf für die Abstimmung");
        assert!(vote.at < end.at);
        clock.advance(Duration::from_secs(20));
        let next = hub.expire(&vote).expect("danach zählt wieder das Spielende");
        assert_eq!(next.at, end.at);
        clock.advance(Duration::from_mins(10));
        assert!(hub.expire(&next).is_none());
        assert_eq!(phones[1].latest_state().expect("Stand")["phase"], "RESULT");
    }

    #[test]
    fn frueh_entschiedene_abstimmung_nimmt_der_naechsten_nicht_den_weckruf() {
        let clock = clock();
        let (mut hub, mut phones) = ready_room(&clock, "GEO_BINGO", 3);
        phones[0].send(&mut hub, &json!({"type": "start"}));
        let first = phones[0].send(&mut hub, &claim()).expect("Weckruf");
        clock.advance(Duration::from_secs(5));
        phones[1].send(&mut hub, &claim());
        phones[1].send(&mut hub, &vote_for_first_claim());
        phones[2].send(&mut hub, &vote_for_first_claim());
        clock.advance(Duration::from_secs(15));
        let second = hub.expire(&first).expect("Weckruf für die zweite Abstimmung");
        clock.advance(Duration::from_secs(5));
        hub.expire(&second);
        assert_eq!(
            phones[2].latest_state().expect("Stand")["geoBingo"]["claims"],
            json!([])
        );
    }

    #[test]
    fn zu_spaete_stimme_zeigt_allen_den_neuen_stand() {
        let clock = clock();
        let (mut hub, mut phones) = ready_room(&clock, "GEO_BINGO", 3);
        phones[0].send(&mut hub, &json!({"type": "start"}));
        phones[0].send(&mut hub, &claim());
        clock.advance(Duration::from_secs(21));
        phones[2].latest_state();
        phones[1].send(&mut hub, &vote_for_first_claim());
        assert_eq!(
            phones[2].latest_state().expect("Stand")["geoBingo"]["claims"],
            json!([])
        );
    }

    #[test]
    fn zu_spaete_meldung_zeigt_allen_das_ergebnis() {
        let clock = clock();
        let (mut hub, mut phones) = ready_room(&clock, "GEO_BINGO", 2);
        phones[0].send(&mut hub, &json!({"type": "start"}));
        clock.advance(Duration::from_mins(10));
        phones[1].latest_state();
        phones[0].send(&mut hub, &claim());
        assert_eq!(phones[1].latest_state().expect("Stand")["phase"], "RESULT");
    }

    #[test]
    fn erneuter_beitritt_zum_eigenen_raum_ersetzt_den_alten_spieler() {
        let config = Config::from_lookup(|_| None).expect("Vorgaben");
        let mut hub = Hub::new(&config, clock());
        let mut phone = Phone::new(&mut hub);
        phone.send(&mut hub, &json!({"type": "create", "name": "Anna"}));
        let code = phone.latest_state().expect("Raum")["code"].clone();
        phone.send(&mut hub, &json!({"type": "join", "code": code, "name": "Ben"}));
        let state = phone.latest_state().expect("Stand");
        let players = state["players"].as_array().expect("Spieler");
        assert_eq!(players.len(), 1);
        assert_eq!(players[0]["name"], "Ben");
        assert_eq!(state["hostId"], players[0]["id"]);
    }

    fn wrong_code() -> Value {
        json!({"type": "join", "code": "0000", "name": "Eva"})
    }

    #[test]
    fn eine_abgeloeste_verbindung_kann_nicht_weiter_mitspielen() {
        let mut hub = Hub::new(&Config::from_lookup(|_| None).expect("Vorgaben"), clock());
        let mut old = Phone::new(&mut hub);
        let way_back = old.create(&mut hub);
        let mut new = Phone::new(&mut hub);
        assert_eq!(new.ask(&mut hub, &way_back)["type"], "state");
        assert_eq!(old.received().pop(), Some(json!({"type": "replaced"})));
        let answer = old.ask(&mut hub, &json!({"type": "selectGame", "game": "TABU"}));
        assert_eq!(answer["key"], "error.noRoom");
        // Schließt sich die alte Verbindung, bleibt der Spieler online
        hub.disconnect(old.id);
        let state = new.ask(&mut hub, &json!({"type": "setReady", "ready": true}));
        assert_eq!(state["state"]["players"][0]["connected"], true);
    }

    #[test]
    fn wird_ein_raum_aufgeraeumt_verlassen_ihn_auch_die_verbindungen() {
        let clock = clock();
        let config = Config::from_lookup(|_| None).expect("Vorgaben");
        let mut hub = Hub::new(&config, Arc::<ManualClock>::clone(&clock));
        let mut phone = Phone::new(&mut hub);
        phone.create(&mut hub);
        clock.advance(MAX_ROOM_IDLE + Duration::from_secs(1));
        hub.remove_idle_rooms();
        assert_eq!(phone.received(), [json!({"type": "left"})]);
        assert_eq!(phone.ask(&mut hub, &json!({"type": "start"}))["key"], "error.noRoom");
    }

    #[test]
    fn ein_eigener_raum_setzt_das_zaehlen_falscher_codes_nicht_zurueck() {
        let mut hub = Hub::new(&Config::from_lookup(|_| None).expect("Vorgaben"), clock());
        let mut phone = Phone::new(&mut hub);
        let way_back = phone.create(&mut hub);
        for _ in 0..9 {
            phone.send(&mut hub, &wrong_code());
        }
        phone.send(&mut hub, &way_back);
        assert_eq!(phone.ask(&mut hub, &wrong_code())["type"], "closed");
    }

    #[test]
    fn codes_raten_wird_auch_ueber_viele_verbindungen_gebremst() {
        let mut hub = Hub::new(&Config::from_lookup(|_| None).expect("Vorgaben"), clock());
        let mut anna = Phone::new(&mut hub);
        let way_back = anna.create(&mut hub);
        for _ in 0..30 {
            Phone::new(&mut hub).send(&mut hub, &wrong_code());
        }
        let right_code = json!({"type": "join", "code": way_back["code"], "name": "Eva"});
        // Auch ein richtiger Code verrät jetzt nichts mehr
        let mut guesser = Phone::new(&mut hub);
        assert_eq!(guesser.ask(&mut hub, &right_code)["key"], "error.rooms.tooManyAttempts");
        let without_secret = json!({"type": "rejoin", "code": way_back["code"], "secret": "falsch"});
        assert_eq!(
            guesser.ask(&mut hub, &without_secret)["key"],
            "error.rooms.tooManyAttempts"
        );
        // Wer seinen Platz nachweist, kommt immer zurück, und andere Adressen sind nicht betroffen
        assert_eq!(Phone::new(&mut hub).ask(&mut hub, &way_back)["type"], "state");
        let mut elsewhere = Phone::from_address(&mut hub, "2.2.2.2");
        assert_eq!(elsewhere.ask(&mut hub, &right_code)["type"], "state");
    }

    #[test]
    fn raeume_am_laufenden_band_werden_gebremst() {
        let mut hub = Hub::new(&Config::from_lookup(|_| None).expect("Vorgaben"), clock());
        for _ in 0..20 {
            let mut phone = Phone::new(&mut hub);
            phone.create(&mut hub);
            hub.disconnect(phone.id);
        }
        let create = json!({"type": "create", "name": "Eva"});
        assert_eq!(
            Phone::new(&mut hub).ask(&mut hub, &create)["key"],
            "error.rooms.tooManyFromAddress"
        );
        assert_eq!(
            Phone::from_address(&mut hub, "2.2.2.2").ask(&mut hub, &create)["type"],
            "state"
        );
    }

    #[test]
    fn verbindungen_sind_insgesamt_und_pro_adresse_begrenzt() {
        let mut config = Config::from_lookup(|_| None).expect("Vorgaben");
        config.max_connections = 3;
        config.max_connections_per_address = 2;
        let mut hub = Hub::new(&config, clock());
        let mut connect = |address: &str| hub.connect(Some(address.to_owned()), mpsc::channel(1).0);
        assert!(connect("1.1.1.1").is_some());
        assert!(connect("1.1.1.1").is_some());
        assert!(connect("1.1.1.1").is_none());
        let other = connect("2.2.2.2").expect("andere Adresse");
        assert!(connect("3.3.3.3").is_none());
        hub.disconnect(other);
        assert!(hub.connect(None, mpsc::channel(1).0).is_some());
    }

    #[test]
    fn eine_verstopfte_verbindung_wird_aufgegeben() {
        let config = Config::from_lookup(|_| None).expect("Vorgaben");
        let mut hub = Hub::new(&config, clock());
        let (outbox, mut inbox) = mpsc::channel(1);
        let id = hub.connect(None, outbox).expect("Platz frei");
        for _ in 0..2 {
            hub.handle_text(id, r#"{"type":"ping"}"#);
        }
        inbox.try_recv().unwrap();
        assert_eq!(inbox.try_recv(), Err(mpsc::error::TryRecvError::Disconnected));
    }
}
