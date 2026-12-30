//! Aktionen in der Lobby: Spielauswahl und Einstellungen. Ändert sich etwas, müssen sich alle neu bereit
//! melden.

use crate::error::{GameError, GameResult};
use crate::game::{
    GameType, GeoBingoOptions, ImpostorOptions, ImpostorWordDistance, NobodyIsPerfectOptions, PlayerId,
    PunktlandungOptions, QuizDuelOptions, TabuOptions, cards, impostor_words, quiz_questions, roles, text,
};
use crate::i18n::Text;

use super::{MAX_PLAYERS, MIN_PLAYER_LIMIT, Room};

impl Room {
    /// Host wirft jemanden raus. Nur in der Lobby, damit keine laufende Runde kaputtgeht.
    pub fn kick(&mut self, requester: &PlayerId, target: &PlayerId) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        if requester == target {
            return Err(GameError::new("error.room.kickSelf"));
        }
        self.require(target)?;
        self.remove_player(target);
        self.touch();
        Ok(())
    }

    pub fn set_player_limit(&mut self, requester: &PlayerId, limit: i32) -> GameResult {
        self.require_host(requester)?;
        let lowest = self.lowest_player_limit();
        let limit = usize::try_from(limit)
            .ok()
            .filter(|limit| (lowest..=MAX_PLAYERS).contains(limit))
            .ok_or_else(|| GameError::from(Text::new("error.room.playerLimit").arg(lowest).arg(MAX_PLAYERS)))?;
        self.player_limit = limit;
        self.touch();
        Ok(())
    }

    pub(super) fn lowest_player_limit(&self) -> usize {
        MIN_PLAYER_LIMIT.max(self.players.len())
    }

    pub fn select_game(&mut self, requester: &PlayerId, game: GameType) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        if self.settings.locked_games.contains(&game) {
            return Err(locked_hint(game).into());
        }
        let changed = game != self.selected_game;
        self.selected_game = game;
        self.apply(changed);
        Ok(())
    }

    /// Ein leeres `raw_custom_word` bedeutet: Wort aus der eingebauten Liste nehmen.
    /// `raw_impostor_word` ist das Wort der Impostor bei Doppelgänger.
    pub fn configure_impostor(
        &mut self,
        requester: &PlayerId,
        sees_category: bool,
        raw_custom_word: &str,
        raw_impostor_word: &str,
    ) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let word = text::clean_word(raw_custom_word)?;
        let impostor_word = text::clean_word(raw_impostor_word)?;
        if impostor_word.is_some() && word.is_none() {
            return Err(GameError::new("error.doppelgaenger.crewWordMissing"));
        }
        let same_words = matches!((&word, &impostor_word), (Some(a), Some(b)) if a.to_lowercase() == b.to_lowercase());
        if same_words {
            return Err(GameError::new("error.doppelgaenger.sameWords"));
        }
        let changed = sees_category != self.impostor_options.impostor_sees_category
            || word != self.custom_word
            || impostor_word != self.custom_impostor_word;
        self.impostor_options.impostor_sees_category = sees_category;
        self.custom_word = word;
        self.custom_impostor_word = impostor_word;
        self.apply(changed);
        Ok(())
    }

    pub fn set_impostor_options(
        &mut self,
        requester: &PlayerId,
        impostor_count: i32,
        random_start_player: bool,
        impostors_see_each_other: bool,
        impostor_word_distance: ImpostorWordDistance,
    ) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let mut options = ImpostorOptions::new(
            impostor_count,
            self.impostor_options.impostor_sees_category,
            random_start_player,
        )?;
        options.impostors_see_each_other = impostors_see_each_other;
        options.impostor_word_distance = impostor_word_distance;
        let changed = options != self.impostor_options;
        self.impostor_options = options;
        self.apply(changed);
        Ok(())
    }

    pub fn set_impostor_categories(&mut self, requester: &PlayerId, categories: &[String]) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        if categories.is_empty() {
            return Err(GameError::new("error.impostor.noCategory"));
        }
        let mut selected = impostor_words::category_ids();
        if categories.iter().any(|category| !selected.contains(category)) {
            return Err(GameError::new("error.impostor.unknownCategory"));
        }
        selected.retain(|id| categories.contains(id));
        let changed = selected != self.impostor_categories;
        self.impostor_categories = selected;
        self.apply(changed);
        Ok(())
    }

    /// `count` fehlt bei einer automatischen Anzahl Werwölfe.
    pub fn configure_werwolf(
        &mut self,
        requester: &PlayerId,
        count: Option<i32>,
        special_roles: Option<&[String]>,
        host_is_game_master: bool,
    ) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let count = count
            .map(|count| {
                usize::try_from(count)
                    .ok()
                    .filter(|count| (1..MAX_PLAYERS).contains(count))
                    .ok_or_else(|| GameError::from(Text::new("error.werwolf.count").arg(MAX_PLAYERS - 1)))
            })
            .transpose()?;
        let special_roles = special_roles.ok_or_else(|| GameError::new("error.werwolf.noRoles"))?;
        let selected = roles::normalize_special(special_roles)?;
        let changed = count != self.werewolf_count
            || selected != self.werwolf_roles
            || host_is_game_master != self.werwolf_host_is_game_master;
        self.werewolf_count = count;
        self.werwolf_roles = selected;
        self.werwolf_host_is_game_master = host_is_game_master;
        self.apply(changed);
        Ok(())
    }

    pub fn configure_tabu(
        &mut self,
        requester: &PlayerId,
        turn_seconds: i32,
        auto_teams: bool,
        team_count: i32,
        target_score: i32,
    ) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let options = TabuOptions::new(turn_seconds, auto_teams, team_count, target_score)?;
        let changed = options != self.tabu_options;
        self.tabu_options = options;
        self.chosen_teams.retain(|_, team| *team < options.team_count());
        self.apply(changed);
        Ok(())
    }

    pub fn set_tabu_categories(&mut self, requester: &PlayerId, categories: &[String]) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        if categories.is_empty() {
            return Err(GameError::new("error.tabu.noCategory"));
        }
        let mut selected = cards::category_ids();
        if categories.iter().any(|category| !selected.contains(category)) {
            return Err(GameError::new("error.tabu.unknownCategory"));
        }
        selected.retain(|id| categories.contains(id));
        let changed = selected != self.tabu_categories;
        self.tabu_categories = selected;
        self.apply(changed);
        Ok(())
    }

    /// Jeder wählt sein Team selbst. Der Host darf auch andere verschieben (`target`).
    pub fn choose_team(&mut self, requester: &PlayerId, target: Option<&PlayerId>, team: i32) -> GameResult {
        self.require(requester)?;
        self.require_lobby()?;
        let player = target.unwrap_or(requester);
        if player != requester {
            self.require_host(requester)?;
        }
        self.require(player)?;
        let team = usize::try_from(team)
            .ok()
            .filter(|team| *team < self.tabu_options.team_count())
            .ok_or_else(|| GameError::new("error.tabu.unknownTeam"))?;
        self.chosen_teams.insert(player.clone(), team);
        self.touch();
        Ok(())
    }

    pub fn configure_nobody_is_perfect(&mut self, requester: &PlayerId, question_count: i32) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let options = NobodyIsPerfectOptions::new(question_count)?;
        let changed = options != self.nobody_is_perfect_options;
        self.nobody_is_perfect_options = options;
        self.apply(changed);
        Ok(())
    }

    pub fn configure_punktlandung(&mut self, requester: &PlayerId, clues_per_player: i32) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let options = PunktlandungOptions::new(clues_per_player)?;
        let changed = options != self.punktlandung_options;
        self.punktlandung_options = options;
        self.apply(changed);
        Ok(())
    }

    pub fn configure_quiz_duel(&mut self, requester: &PlayerId, question_count: i32) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let options = QuizDuelOptions::new(question_count)?;
        let changed = options != self.quiz_duel_options;
        self.quiz_duel_options = options;
        self.apply(changed);
        Ok(())
    }

    pub fn set_quiz_duel_categories(&mut self, requester: &PlayerId, categories: &[String]) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        if categories.is_empty() {
            return Err(GameError::new("error.quiz.noCategory"));
        }
        let mut selected = quiz_questions::category_ids();
        if categories.iter().any(|category| !selected.contains(category)) {
            return Err(GameError::new("error.quiz.unknownCategory"));
        }
        selected.retain(|id| categories.contains(id));
        let changed = selected != self.quiz_categories;
        self.quiz_categories = selected;
        self.apply(changed);
        Ok(())
    }

    pub fn configure_buzzer(&mut self, requester: &PlayerId, lockout: bool) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let changed = lockout != self.buzzer_lockout;
        self.buzzer_lockout = lockout;
        self.apply(changed);
        Ok(())
    }

    pub fn configure_geo_bingo(&mut self, requester: &PlayerId, minutes: i32, size: i32) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let options = self.geo_bingo_options.with_time_and_size(minutes, size)?;
        self.change_geo_bingo_options(options);
        Ok(())
    }

    /// Eigene Begriffe für die Karte, die ganze Liste auf einmal.
    pub fn set_geo_bingo_motifs(&mut self, requester: &PlayerId, motifs: &[String]) -> GameResult {
        self.require_host(requester)?;
        self.require_lobby()?;
        let options = self.geo_bingo_options.with_motifs(motifs)?;
        self.change_geo_bingo_options(options);
        Ok(())
    }

    fn change_geo_bingo_options(&mut self, options: GeoBingoOptions) {
        let changed = options != self.geo_bingo_options;
        self.geo_bingo_options = options;
        self.apply(changed);
    }

    fn apply(&mut self, changed: bool) {
        if changed {
            self.reset_ready();
        }
        self.touch();
    }
}

pub(super) fn locked_hint(game: GameType) -> Text {
    Text::new("hint.locked").arg(game.display_name())
}
