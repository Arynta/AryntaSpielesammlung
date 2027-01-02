//! Spielstart und Aktionen während eines Spiels.

use chrono::{DateTime, Utc};
use rand::Rng;
use rand::seq::SliceRandom;

use crate::error::{GameError, GameResult};
use crate::game::{
    BuzzerGame, Game, GameType, GeoBingoGame, ImpostorGame, NobodyIsPerfectGame, PlayerId, QuizDuelGame, SecretWord,
    Spot, StreetViewSource, TabuGame, WavelengthGame, WerwolfGame, geo_bingo, opposite_pairs, questions,
    quiz_questions,
};
use crate::i18n::{Language, Text};

use super::lobby::locked_hint;
use super::{MAX_ABSENCE, Room, remember};

/// Holt das laufende Spiel einer Art heraus, sonst ist die Aktion gerade nicht möglich.
macro_rules! running {
    ($room:expr, $variant:ident) => {
        match &mut $room.game {
            Some(Game::$variant(game)) => Ok(game),
            _ => Err(GameError::new("error.room.notNow")),
        }
    };
}

impl Room {
    pub fn start(&mut self, requester: &PlayerId, rng: &mut impl Rng) -> GameResult {
        self.require_host(requester)?;
        if self.game.is_some() {
            return Err(GameError::new("error.room.alreadyStarted"));
        }
        self.require_startable()?;
        let game = self.new_game(self.selected_game, 1, rng)?;
        self.begin(game);
        Ok(())
    }

    /// Impostor: neue Runde mit neuem Wort. Tabu, Nobody is Perfect, Quiz-Duell, Wavelength: neues Spiel.
    /// Alles erst, wenn alle bereit sind.
    pub fn next_round(&mut self, requester: &PlayerId, rng: &mut impl Rng) -> GameResult {
        self.require_host(requester)?;
        let Some(finished) = self.game.as_ref().filter(|game| game.between_rounds()) else {
            return Err(GameError::new("error.room.roundNotOver"));
        };
        let (kind, round) = match finished {
            Game::Impostor(game) => (game.game_type(), game.round() + 1),
            Game::Tabu(_) => (GameType::Tabu, 1),
            Game::NobodyIsPerfect(_) => (GameType::NobodyIsPerfect, 1),
            Game::QuizDuel(_) => (GameType::QuizDuel, 1),
            Game::Wavelength(_) => (GameType::Wavelength, 1),
            Game::GeoBingo(game) => (GameType::GeoBingo, game.round() + 1),
            Game::Werwolf(_) | Game::Buzzer(_) => return Err(GameError::new("error.room.notNow")),
        };
        self.require_startable()?;
        let game = self.new_game(kind, round, rng)?;
        self.bank_impostor_points();
        self.begin(game);
        Ok(())
    }

    /// Zurück in die Lobby, z. B. um ein anderes Spiel zu wählen.
    pub fn back_to_lobby(&mut self, requester: &PlayerId) -> GameResult {
        self.require_host(requester)?;
        self.return_to_lobby();
        Ok(())
    }

    pub(super) fn return_to_lobby(&mut self) {
        self.bank_impostor_points();
        let now = self.clock.now();
        self.players.retain(|_, player| {
            player.seat_held_until = player.offline_since.map(|since| since + MAX_ABSENCE);
            player.connected || player.seat_held_until.is_some_and(|until| until > now)
        });
        self.impostor_scores.retain(|id, _| self.players.contains_key(id));
        for player in self.players.values_mut() {
            player.alive = true;
        }
        self.game = None;
        self.reset_ready();
        self.touch();
    }

    /// Wann der Host wechselt oder der nächste freigehaltene Platz verfällt, je nachdem, was früher kommt.
    pub fn absence_ends_at(&self) -> Option<DateTime<Utc>> {
        let now = self.clock.now();
        let host_since = self
            .host_id
            .as_ref()
            .and_then(|host| self.players.get(host))
            .and_then(|host| host.offline_since);
        self.players
            .values()
            .filter(|_| self.game.is_none())
            .filter_map(|player| player.seat_held_until)
            .chain(host_since.map(|since| since + MAX_ABSENCE))
            .filter(|until| *until > now)
            .min()
    }

    /// Für die Uhr im Server: löst einen abwesenden Host ab und gibt abgelaufene Plätze frei. `true`, wenn sich
    /// etwas geändert hat.
    pub fn expire_absences(&mut self) -> bool {
        let seats_expired = self.expire_held_seats();
        self.replace_gone_host() || seats_expired
    }

    /// Im Spiel verfällt kein Platz, sonst fehlte mitten in der Runde jemand.
    fn expire_held_seats(&mut self) -> bool {
        if self.game.is_some() {
            return false;
        }
        let now = self.clock.now();
        let expired: Vec<PlayerId> = self
            .players
            .values()
            .filter(|player| player.seat_held_until.is_some_and(|until| until <= now))
            .map(|player| player.id().clone())
            .collect();
        for player in &expired {
            self.remove_player(player);
        }
        !expired.is_empty()
    }

    // ---- Werwolf -------------------------------------------------------

    /// Zwischen Nacht und Tag umschalten.
    pub fn next_phase(&mut self, requester: &PlayerId) -> GameResult {
        self.require_host(requester)?;
        running!(self, Werwolf)?.next_phase();
        self.touch();
        Ok(())
    }

    /// Spielleitung: jemanden als tot abhaken oder zurückholen.
    pub fn set_alive(&mut self, requester: &PlayerId, target: &PlayerId, alive: bool) -> GameResult {
        self.require_host(requester)?;
        if running!(self, Werwolf)?.role_of(target).is_none() {
            return Err(GameError::new("error.werwolf.noRole"));
        }
        self.require_mut(target)?.alive = alive;
        self.touch();
        Ok(())
    }

    // ---- Impostor ------------------------------------------------------

    /// Hinweise sind gegeben, jetzt wird abgestimmt.
    pub fn start_voting(&mut self, requester: &PlayerId) -> GameResult {
        self.require_host(requester)?;
        running!(self, Impostor)?.start_voting(&self.players)?;
        self.touch();
        Ok(())
    }

    pub fn vote(&mut self, voter: &PlayerId, target: &PlayerId) -> GameResult {
        self.require(voter)?;
        running!(self, Impostor)?.vote(voter, target, &self.players)?;
        self.touch();
        Ok(())
    }

    /// Schreibt die Punkte der beendeten Runde gut. Nur aufrufen, wenn die Runde gleich danach verworfen wird,
    /// sonst zählt sie doppelt.
    fn bank_impostor_points(&mut self) {
        if let Some(Game::Impostor(game)) = &self.game {
            for id in self.players.keys() {
                *self.impostor_scores.entry(id.clone()).or_insert(0) += game.points_of(id);
            }
        }
    }

    // ---- Nobody is Perfect, Quiz-Duell und Wavelength ----------------

    pub fn submit_answer(&mut self, requester: &PlayerId, answer: &str) -> GameResult {
        self.require(requester)?;
        running!(self, NobodyIsPerfect)?.submit_answer(requester, answer, &self.players)?;
        self.touch();
        Ok(())
    }

    pub fn submit_clue(&mut self, requester: &PlayerId, clue: &str) -> GameResult {
        self.require(requester)?;
        running!(self, Wavelength)?.submit_clue(requester, clue)?;
        self.touch();
        Ok(())
    }

    /// Den Zeiger auf der Skala setzen, 0 ist ganz links und 100 ganz rechts.
    pub fn tip_position(&mut self, requester: &PlayerId, position: i32) -> GameResult {
        self.require(requester)?;
        running!(self, Wavelength)?.tip(requester, position, &self.players)?;
        self.touch();
        Ok(())
    }

    pub fn guess_answer(&mut self, requester: &PlayerId, choice_id: &str) -> GameResult {
        self.require(requester)?;
        match &mut self.game {
            Some(Game::NobodyIsPerfect(game)) => game.guess(requester, choice_id, &self.players)?,
            Some(Game::QuizDuel(game)) => game.guess(requester, choice_id, &self.players)?,
            _ => return Err(GameError::new("error.room.notNow")),
        }
        self.touch();
        Ok(())
    }

    /// Spielleitung: nicht länger auf die warten, die noch schreiben oder tippen.
    pub fn skip_waiting(&mut self, requester: &PlayerId) -> GameResult {
        self.require_host(requester)?;
        match &mut self.game {
            Some(Game::NobodyIsPerfect(game)) => game.skip_waiting()?,
            Some(Game::QuizDuel(game)) => game.skip_waiting()?,
            Some(Game::Wavelength(game)) => game.skip_waiting()?,
            _ => return Err(GameError::new("error.room.notNow")),
        }
        self.touch();
        Ok(())
    }

    pub fn next_question(&mut self, requester: &PlayerId) -> GameResult {
        self.require_host(requester)?;
        match &mut self.game {
            Some(Game::NobodyIsPerfect(game)) => game.next_question()?,
            Some(Game::QuizDuel(game)) => game.next_question()?,
            Some(Game::Wavelength(game)) => game.next_round()?,
            _ => return Err(GameError::new("error.room.notNow")),
        }
        self.touch();
        Ok(())
    }

    // ---- Buzzer --------------------------------------------------------

    pub fn press_buzzer(&mut self, requester: &PlayerId) -> GameResult {
        self.require(requester)?;
        let now = self.clock.now();
        running!(self, Buzzer)?.press(requester, now)?;
        self.touch();
        Ok(())
    }

    /// Spielleitung: Liste leeren, alle dürfen wieder drücken.
    pub fn release_buzzer(&mut self, requester: &PlayerId) -> GameResult {
        self.require_host(requester)?;
        running!(self, Buzzer)?.release();
        self.touch();
        Ok(())
    }

    /// Spielleitung: War die Antwort des Ersten richtig?
    pub fn judge_buzzer(&mut self, requester: &PlayerId, target: &PlayerId, correct: bool) -> GameResult {
        self.require_host(requester)?;
        running!(self, Buzzer)?.judge(target, correct);
        self.touch();
        Ok(())
    }

    // ---- Geo-Bingo -----------------------------------------------------

    pub fn claim_geo_bingo_field(&mut self, requester: &PlayerId, field: i32, spot: Spot) -> GameResult {
        self.require(requester)?;
        let now = self.clock.now();
        let game = running!(self, GeoBingo)?;
        // Erst abgelaufene Fristen abarbeiten, damit niemand nach Spielende noch etwas meldet
        game.expire(now);
        game.claim(requester, field, spot, now, &self.players)?;
        self.touch();
        Ok(())
    }

    pub fn vote_geo_bingo(&mut self, requester: &PlayerId, claim_id: &str, accept: bool) -> GameResult {
        self.require(requester)?;
        let now = self.clock.now();
        let game = running!(self, GeoBingo)?;
        game.expire(now);
        game.vote(requester, claim_id, accept, &self.players)?;
        self.touch();
        Ok(())
    }

    /// Für die Uhr im Server: beendet Abstimmungen und das Spiel pünktlich. `true`, wenn sich etwas
    /// geändert hat.
    pub fn expire_geo_bingo(&mut self) -> bool {
        let now = self.clock.now();
        running!(self, GeoBingo).is_ok_and(|game| game.expire(now))
    }

    /// Wann sich im laufenden Geo-Bingo als Nächstes von selbst etwas ändert.
    pub fn geo_bingo_deadline(&self) -> Option<DateTime<Utc>> {
        match &self.game {
            Some(Game::GeoBingo(game)) => game.next_deadline(),
            _ => None,
        }
    }

    // ---- Tabu ----------------------------------------------------------

    pub fn start_turn(&mut self, requester: &PlayerId) -> GameResult {
        self.require(requester)?;
        let is_host = self.host_id.as_ref() == Some(requester);
        let now = self.clock.now();
        running!(self, Tabu)?.start_turn(requester, is_host, now)?;
        self.touch();
        Ok(())
    }

    pub fn word_correct(&mut self, requester: &PlayerId) -> GameResult {
        self.running_tabu(requester)?
            .map_or(Ok(()), |game| game.correct(requester))
    }

    pub fn word_skip(&mut self, requester: &PlayerId) -> GameResult {
        self.running_tabu(requester)?
            .map_or(Ok(()), |game| game.skip(requester))
    }

    pub fn buzz(&mut self, requester: &PlayerId) -> GameResult {
        self.running_tabu(requester)?
            .map_or(Ok(()), |game| game.buzz(requester))
    }

    pub fn cancel_turn(&mut self, requester: &PlayerId) -> GameResult {
        let is_host = self.host_id.as_ref() == Some(requester);
        self.running_tabu(requester)?
            .map_or(Ok(()), |game| game.cancel_turn(requester, is_host))
    }

    /// Für die Uhr im Server: beendet den Zug, wenn die Zeit um ist. `true`, wenn sich etwas geändert hat.
    pub fn expire_tabu_turn(&mut self) -> bool {
        let now = self.clock.now();
        running!(self, Tabu).is_ok_and(|game| game.expire_turn(now))
    }

    /// Wann der laufende Zug endet, falls gerade einer läuft.
    pub fn tabu_turn_ends_at(&self) -> Option<DateTime<Utc>> {
        match &self.game {
            Some(Game::Tabu(game)) => game.turn_ends_at(),
            _ => None,
        }
    }

    /// Das Wort auf der Karte, die gerade liegt.
    pub fn tabu_word(&self) -> Option<&str> {
        match &self.game {
            Some(Game::Tabu(game)) => game.card().map(|card| card.word.as_str()),
            _ => None,
        }
    }

    /// Ist die Zeit schon um, endet zuerst der Zug und der Knopfdruck kommt zu spät (`None`). Sonst gibt
    /// es das Spiel zurück, damit die Aktion ausgeführt wird.
    fn running_tabu(&mut self, requester: &PlayerId) -> GameResult<Option<&mut TabuGame>> {
        self.require(requester)?;
        running!(self, Tabu)?;
        self.touch();
        let now = self.clock.now();
        let game = running!(self, Tabu)?;
        Ok((!game.expire_turn(now)).then_some(&mut **game))
    }

    // ---- Start ---------------------------------------------------------

    /// Warum noch nicht gestartet werden kann.
    pub(super) fn start_blocker(&self) -> Option<Text> {
        // Falls das voreingestellte Spiel selbst gesperrt ist
        if self.settings.locked_games.contains(&self.selected_game) {
            return Some(locked_hint(self.selected_game));
        }
        let host_sits_out = self.host_sits_out(self.selected_game);
        let playing = self.playing(self.selected_game);
        let min_players = self.selected_game.min_players();
        if playing < min_players {
            let key = if host_sits_out {
                "hint.missingPlayersWithoutGameMaster"
            } else {
                "hint.missingPlayers"
            };
            return Some(Text::new(key).arg(min_players - playing));
        }
        let settings_problem = match self.selected_game {
            GameType::Werwolf => {
                crate::game::role_distribution::problem(playing, self.werewolf_count, &self.werwolf_roles)
            }
            GameType::Impostor => self.impostor_options.problem(playing),
            GameType::Doppelgaenger => self
                .impostor_options
                .problem(playing)
                .or_else(|| self.custom_impostor_word_missing().then(impostor_word_missing)),
            GameType::Tabu => self.tabu_problem(),
            GameType::NobodyIsPerfect
            | GameType::QuizDuel
            | GameType::Wavelength
            | GameType::Buzzer
            | GameType::GeoBingo => None,
        };
        if settings_problem.is_some() {
            return settings_problem;
        }
        let online = self.players.values().filter(|p| p.connected).count();
        let ready = self.players.values().filter(|p| p.connected && p.ready).count();
        (ready < online).then(|| Text::new("hint.waitForReady").arg(ready).arg(online))
    }

    fn require_startable(&self) -> GameResult {
        self.start_blocker().map_or(Ok(()), |blocker| Err(blocker.into()))
    }

    /// Wie viele bei diesem Spiel mitspielen würden, also alle ohne Spielleitung.
    pub(super) fn playing(&self, game: GameType) -> usize {
        self.players.len().saturating_sub(usize::from(self.host_sits_out(game)))
    }

    /// Spielt der Host nicht mit, weil er ein eigenes Wort gewählt hat, Werwolf leitet oder den Buzzer
    /// bedient?
    fn host_sits_out(&self, game: GameType) -> bool {
        match game {
            GameType::Impostor | GameType::Doppelgaenger => self.custom_word.is_some(),
            GameType::Werwolf => self.werwolf_host_is_game_master,
            GameType::Buzzer => true,
            GameType::Tabu
            | GameType::NobodyIsPerfect
            | GameType::QuizDuel
            | GameType::Wavelength
            | GameType::GeoBingo => false,
        }
    }

    fn begin(&mut self, game: Game) {
        self.game = Some(game);
        self.reset_ready();
        self.touch();
    }

    fn new_game(&mut self, kind: GameType, round: u32, rng: &mut impl Rng) -> GameResult<Game> {
        let game_master = self.host_id.clone().filter(|_| self.host_sits_out(kind));
        let participants: Vec<PlayerId> = self
            .players
            .keys()
            .filter(|id| game_master.as_ref() != Some(*id))
            .cloned()
            .collect();
        Ok(match kind {
            GameType::Werwolf => Game::Werwolf(WerwolfGame::new(
                participants,
                game_master,
                self.werewolf_count,
                &self.werwolf_roles,
                rng,
            )?),
            GameType::Impostor | GameType::Doppelgaenger => {
                let secret = self.next_secret(kind, rng)?;
                Game::Impostor(self.new_impostor_round(participants, game_master, secret, round, rng)?)
            }
            GameType::Tabu => {
                let teams = self.tabu_teams(rng);
                let language = self.content_language();
                let categories = self.tabu_categories.clone();
                Game::Tabu(Box::new(TabuGame::new(
                    teams,
                    self.tabu_options,
                    categories,
                    language,
                    rng,
                )?))
            }
            GameType::NobodyIsPerfect => {
                let count = self.nobody_is_perfect_options.question_count();
                let picked = questions::pick(self.content_language(), count, &self.used_questions, rng);
                remember(&mut self.used_questions, picked.iter().map(|q| q.question.clone()));
                Game::NobodyIsPerfect(Box::new(NobodyIsPerfectGame::new(participants, picked, rng)?))
            }
            GameType::QuizDuel => {
                let picked = quiz_questions::pick(
                    &self.quiz_categories,
                    self.quiz_duel_options.question_count(),
                    &mut self.used_quiz_questions,
                    rng,
                );
                Game::QuizDuel(Box::new(QuizDuelGame::new(participants, picked, rng)?))
            }
            GameType::Wavelength => {
                let count = self.wavelength_options.clues_per_player() * participants.len();
                let picked = opposite_pairs::pick(self.content_language(), count, &self.used_opposite_pairs, rng);
                remember(&mut self.used_opposite_pairs, picked.iter().map(|p| p.left.clone()));
                Game::Wavelength(Box::new(WavelengthGame::new(participants, picked, rng)?))
            }
            GameType::Buzzer => Game::Buzzer(BuzzerGame::new(participants, self.buzzer_lockout)),
            GameType::GeoBingo => Game::GeoBingo(self.new_geo_bingo(participants, round, rng)),
        })
    }

    /// Wörter, Karten, Fragen und Orte kommen in der Sprache der Spielleitung, damit alle dasselbe sehen.
    fn content_language(&self) -> Language {
        self.host_id
            .as_ref()
            .and_then(|host| self.players.get(host))
            .map_or_else(Language::default, |host| host.language)
    }

    fn custom_impostor_word_missing(&self) -> bool {
        self.custom_word.is_some() && self.custom_impostor_word.is_none()
    }

    /// Das eigene Wort des Hosts, sonst eins aus der Liste. Bei Doppelgänger ein Wortpaar.
    fn next_secret(&self, kind: GameType, rng: &mut impl Rng) -> GameResult<SecretWord> {
        let with_pair = kind == GameType::Doppelgaenger;
        if let Some(word) = &self.custom_word {
            let impostor_word = if with_pair {
                Some(self.custom_impostor_word.clone().ok_or_else(impostor_word_missing)?)
            } else {
                None
            };
            return Ok(SecretWord {
                word: word.clone(),
                category: None,
                impostor_word,
            });
        }
        let language = self.content_language();
        if with_pair {
            let mut pair = SecretWord::pick_pair(language, &self.impostor_categories, &self.used_words, rng)?;
            let distance = self.impostor_options.impostor_word_distance();
            pair.draw_impostor_word(distance, language, &self.impostor_categories, rng);
            Ok(pair)
        } else {
            SecretWord::pick(language, &self.impostor_categories, &self.used_words, rng)
        }
    }

    fn new_impostor_round(
        &mut self,
        participants: Vec<PlayerId>,
        game_master: Option<PlayerId>,
        secret: SecretWord,
        round: u32,
        rng: &mut impl Rng,
    ) -> GameResult<ImpostorGame> {
        let words: Vec<String> = std::iter::once(secret.word.clone())
            .chain(secret.impostor_word.clone())
            .collect();
        let next = ImpostorGame::new(participants, game_master, secret, self.impostor_options, round, rng)?;
        // Ein eigenes Wort gilt nur für eine Runde, danach spielt der Host wieder mit
        self.custom_word = None;
        self.custom_impostor_word = None;
        remember(&mut self.used_words, words);
        Ok(next)
    }

    fn new_geo_bingo(&mut self, participants: Vec<PlayerId>, round: u32, rng: &mut impl Rng) -> GeoBingoGame {
        let language = self.content_language();
        let place = geo_bingo::data::pick_place(language, &self.used_places, rng);
        remember(&mut self.used_places, [place.name.clone()]);
        let size = self.geo_bingo_options.size();
        let board = geo_bingo::data::pick_motifs(language, self.geo_bingo_options.motifs(), size * size, rng);
        let setup = geo_bingo::Setup {
            participants,
            place,
            source: self.street_view_source(),
            board,
            size,
            minutes: self.geo_bingo_options.minutes(),
            round,
        };
        GeoBingoGame::new(setup, self.clock.now())
    }

    /// Google, wenn das Tageslimit noch für alle reicht, die in diesem Raum noch keinen Google-Viewer
    /// haben. Sonst Mapillary für die ganze Runde, damit alle dieselben Bilder sehen und Funde zeigen können.
    fn street_view_source(&mut self) -> StreetViewSource {
        let budget = &self.settings.street_view_budget;
        if !budget.enabled() {
            return StreetViewSource::Mapillary;
        }
        let fresh: Vec<PlayerId> = self
            .players
            .keys()
            .filter(|id| !self.google_viewers.contains(*id))
            .cloned()
            .collect();
        let count = u32::try_from(fresh.len()).unwrap_or(u32::MAX);
        if count > 0 && !budget.reserve(count) {
            return StreetViewSource::Mapillary;
        }
        self.google_viewers.extend(fresh);
        StreetViewSource::Google
    }

    fn tabu_teams(&self, rng: &mut impl Rng) -> Vec<Vec<PlayerId>> {
        let team_count = self.tabu_options.team_count();
        if !self.tabu_options.auto_teams() {
            return self.chosen_team_ids();
        }
        let mut all: Vec<PlayerId> = self.players.keys().cloned().collect();
        all.shuffle(rng);
        let mut teams = vec![Vec::new(); team_count];
        for (i, player) in all.into_iter().enumerate() {
            teams[i % team_count].push(player);
        }
        teams
    }

    /// Spieler-IDs pro Team, so wie sie gerade gewählt sind.
    pub(super) fn chosen_team_ids(&self) -> Vec<Vec<PlayerId>> {
        (0..self.tabu_options.team_count())
            .map(|team| {
                self.players
                    .keys()
                    .filter(|id| self.chosen_teams.get(*id) == Some(&team))
                    .cloned()
                    .collect()
            })
            .collect()
    }

    fn tabu_problem(&self) -> Option<Text> {
        let sizes: Vec<usize> = self.chosen_team_ids().iter().map(Vec::len).collect();
        let unassigned = self.players.len().saturating_sub(sizes.iter().sum());
        self.tabu_options.problem(self.players.len(), &sizes, unassigned)
    }
}

fn impostor_word_missing() -> Text {
    Text::new("hint.doppelgaenger.impostorWordMissing")
}
