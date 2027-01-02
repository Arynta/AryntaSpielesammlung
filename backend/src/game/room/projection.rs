//! Baut die Ansicht für genau einen Spieler. Fremde Rollen und Wörter stehen hier nie drin.

use crate::error::GameResult;
use crate::game::{
    BuzzerSettings, Game, GameOption, GameType, GeoBingoOptions, GeoBingoSettings, ImpostorSettings,
    NobodyIsPerfectSettings, Phase, PlayerId, PlayerLimit, PlayerView, QuizDuelSettings, RoleCard, RoomView,
    TabuSettings, WavelengthSettings, WerwolfSettings, You, cards, impostor_words, quiz_questions, role_distribution,
    roles,
};
use crate::i18n::Language;

use super::{MAX_PLAYERS, Room};

impl Room {
    pub fn phase(&self) -> Phase {
        self.game.as_ref().map_or(Phase::Lobby, Game::phase)
    }

    pub fn round(&self) -> u32 {
        self.game.as_ref().map_or(0, Game::round)
    }

    pub fn view_for(&self, player: &PlayerId) -> GameResult<RoomView> {
        let me = self.require(player)?;
        let language = me.language();
        let is_host = self.host_id.as_ref() == Some(player);
        let now = self.clock.now();

        let can_choose_next = self.game.as_ref().is_none_or(Game::between_rounds);
        let start_hint = can_choose_next.then(|| self.start_blocker()).flatten();

        let mut view = RoomView {
            code: self.code.to_string(),
            game: self.selected_game,
            games: self.game_options(language),
            impostor_settings: self.impostor_settings(language, is_host),
            werwolf_settings: self.werwolf_settings(language),
            tabu_settings: self.tabu_settings(language),
            nobody_is_perfect_settings: NobodyIsPerfectSettings {
                question_count: self.nobody_is_perfect_options.question_count(),
            },
            quiz_duel_settings: self.quiz_duel_settings(language),
            wavelength_settings: WavelengthSettings {
                clues_per_player: self.wavelength_options.clues_per_player(),
            },
            buzzer_settings: BuzzerSettings {
                lockout: self.buzzer_lockout,
            },
            geo_bingo_settings: self.geo_bingo_settings(),
            player_limit: PlayerLimit {
                value: self.player_limit,
                min: self.lowest_player_limit(),
                max: MAX_PLAYERS,
            },
            phase: self.phase(),
            round: self.round(),
            host_id: self.host_id.clone(),
            players: self
                .players
                .values()
                .map(|p| PlayerView {
                    id: p.id().clone(),
                    name: p.name().to_owned(),
                    alive: p.alive(),
                    connected: p.connected(),
                    ready: p.ready(),
                    waiting: self.is_waiting(p.id()),
                })
                .collect(),
            can_start: can_choose_next && start_hint.is_none(),
            start_hint: start_hint.map(|hint| hint.in_language(language)),
            you: You {
                id: me.id().clone(),
                name: me.name().to_owned(),
                host: is_host,
                ready: me.ready(),
            },
            werwolf: None,
            impostor: None,
            tabu: None,
            nobody_is_perfect: None,
            quiz_duel: None,
            wavelength: None,
            buzzer: None,
            geo_bingo: None,
        };
        // Die Spiele halten jeden Unbekannten für einen normalen Mitspieler und würden ihm z. B. das Wort zeigen
        match self.game.as_ref().filter(|_| !self.is_waiting(player)) {
            None => {}
            Some(Game::Werwolf(game)) => view.werwolf = game.view_for(player, &self.players, language),
            Some(Game::Impostor(game)) => {
                view.impostor = Some(game.view_for(player, &self.players, &self.impostor_scores));
            }
            Some(Game::Tabu(game)) => view.tabu = Some(game.view_for(player, now, language)),
            Some(Game::NobodyIsPerfect(game)) => view.nobody_is_perfect = Some(game.view_for(player)),
            Some(Game::QuizDuel(game)) => view.quiz_duel = Some(game.view_for(player, language)),
            Some(Game::Wavelength(game)) => view.wavelength = Some(game.view_for(player)),
            Some(Game::Buzzer(game)) => view.buzzer = Some(game.view_for(player, is_host)),
            Some(Game::GeoBingo(game)) => view.geo_bingo = Some(game.view_for(player, now)),
        }
        Ok(view)
    }

    /// Ob die Lobby gerade die Einstellungen dieses Spiels zeigt. Nur dann gehen Rollen und Kategorien
    /// mit, sonst bekäme jeder Spieler bei jeder Änderung ein Vielfaches an Daten.
    fn shows_settings_of(&self, game: GameType) -> bool {
        self.game.is_none() && self.selected_game == game
    }

    fn game_options(&self, language: Language) -> Vec<GameOption> {
        GameType::ALL
            .into_iter()
            .filter(|game| self.game.is_none() || self.selected_game == *game)
            .map(|game| GameOption {
                game,
                name: game.display_name().in_language(language),
                // In der Lobby alle, damit die App für die längste Platz lassen kann
                description: if self.game.is_none() {
                    game.description().in_language(language)
                } else {
                    String::new()
                },
                min_players: game.min_players(),
                locked: self.settings.locked_games.contains(&game),
            })
            .collect()
    }

    fn impostor_settings(&self, language: Language, is_host: bool) -> ImpostorSettings {
        let shown = self.shows_settings_of(GameType::Impostor) || self.shows_settings_of(GameType::Doppelgaenger);
        ImpostorSettings {
            impostor_sees_category: self.impostor_options.impostor_sees_category(),
            custom_word_set: self.custom_word.is_some(),
            custom_word: self.custom_word.clone().filter(|_| is_host),
            custom_impostor_word: self.custom_impostor_word.clone().filter(|_| is_host),
            all_categories: list_if(shown, impostor_words::category_ids),
            category_names: list_if(shown, || impostor_words::category_names(language)),
            selected_categories: self.impostor_categories.clone(),
            impostor_count: self.impostor_options.impostor_count(),
            max_impostor_count: self.playing(GameType::Impostor),
            random_start_player: self.impostor_options.random_start_player(),
            impostors_see_each_other: self.impostor_options.impostors_see_each_other(),
            impostor_word_distance: self.impostor_options.impostor_word_distance(),
        }
    }

    fn werwolf_settings(&self, language: Language) -> WerwolfSettings {
        let game_masters = usize::from(self.werwolf_host_is_game_master);
        let playing = self.players.len().saturating_sub(game_masters);
        WerwolfSettings {
            werewolf_count: self.werewolf_count,
            effective_werewolf_count: role_distribution::werewolves(playing, self.werewolf_count),
            all_roles: list_if(self.shows_settings_of(GameType::Werwolf), || {
                roles::special(Language::De)
                    .map(|role| RoleCard::new(role, language))
                    .collect()
            }),
            selected_roles: self.werwolf_roles.clone(),
            host_is_game_master: self.werwolf_host_is_game_master,
        }
    }

    fn tabu_settings(&self, language: Language) -> TabuSettings {
        let shown = self.shows_settings_of(GameType::Tabu);
        TabuSettings {
            all_categories: list_if(shown, cards::category_ids),
            category_names: list_if(shown, || cards::category_names(language)),
            selected_categories: self.tabu_categories.clone(),
            turn_seconds: self.tabu_options.turn_seconds(),
            auto_teams: self.tabu_options.auto_teams(),
            team_count: self.tabu_options.team_count(),
            target_score: self.tabu_options.target_score(),
            teams: self.chosen_team_ids(),
        }
    }

    fn quiz_duel_settings(&self, language: Language) -> QuizDuelSettings {
        let shown = self.shows_settings_of(GameType::QuizDuel);
        QuizDuelSettings {
            question_count: self.quiz_duel_options.question_count(),
            all_categories: list_if(shown, quiz_questions::category_ids),
            category_names: list_if(shown, || quiz_questions::category_names(language)),
            selected_categories: self.quiz_categories.clone(),
        }
    }

    fn geo_bingo_settings(&self) -> GeoBingoSettings {
        GeoBingoSettings {
            minutes: self.geo_bingo_options.minutes(),
            min_minutes: GeoBingoOptions::MIN_MINUTES,
            max_minutes: GeoBingoOptions::MAX_MINUTES,
            size: self.geo_bingo_options.size(),
            min_size: GeoBingoOptions::MIN_SIZE,
            max_size: GeoBingoOptions::MAX_SIZE,
            motifs: self.geo_bingo_options.motifs().to_vec(),
            max_motifs: GeoBingoOptions::MAX_MOTIFS,
            max_motif_length: GeoBingoOptions::MAX_MOTIF_LENGTH,
        }
    }
}

fn list_if<T>(shown: bool, list: impl FnOnce() -> Vec<T>) -> Vec<T> {
    if shown { list() } else { Vec::new() }
}
