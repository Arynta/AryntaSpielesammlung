//! Werwolf: Rollen werden geheim verteilt, die Spielleitung schaltet zwischen Nacht und Tag um.
//! Gesprochen und abgestimmt wird am Tisch.

use std::collections::HashMap;

use rand::Rng;
use serde::Deserialize;

use crate::error::GameResult;
use crate::i18n::Language;

use super::player::{PlayerId, Roster, name_of};
use super::{Phase, RoleAssignment, RoleCard, WerwolfView};

/// Eine Rolle aus `games/werwolf-roles.json`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Role {
    pub id: String,
    pub name: String,
    pub team: String,
    pub description: String,
    /// Wacht mit den Wölfen auf: kennt die anderen aus dem Rudel und wird von ihnen erkannt.
    #[serde(default)]
    pub wolf_pack: bool,
    /// Kennt das Rudel, wird von ihm aber nicht erkannt (Günstling).
    #[serde(default)]
    pub sees_wolf_pack: bool,
}

/// Alle Rollen. Die Spiellogik arbeitet mit den IDs, Namen und Beschreibungen kommen erst in der
/// Ansicht in der Sprache des Spielers dazu.
pub mod roles {
    use std::sync::LazyLock;

    use serde::Deserialize;

    use crate::error::{GameError, GameResult};
    use crate::game::data::{PerLanguage, game_data};
    use crate::i18n::{Language, Text};

    use super::Role;

    pub const VILLAGER: &str = "DORFBEWOHNER";
    pub const WEREWOLF: &str = "WERWOLF";
    pub const SEER: &str = "SEHERIN";
    /// Mit Dieb kommen zwei Karten mehr ins Spiel, aus denen er tauschen darf.
    pub const THIEF: &str = "DIEB";
    pub const THIEF_EXTRA_CARDS: usize = 2;

    #[derive(Debug, Deserialize)]
    struct Team {
        id: String,
        name: String,
    }

    #[derive(Debug, Deserialize)]
    struct RoleFile {
        teams: Vec<Team>,
        roles: Vec<Role>,
    }

    static FILES: LazyLock<PerLanguage<RoleFile>> = game_data!("werwolf-roles");

    fn file(language: Language) -> &'static RoleFile {
        LazyLock::force(&FILES).get(language)
    }

    pub fn by_id(id: &str, language: Language) -> GameResult<&'static Role> {
        file(language)
            .roles
            .iter()
            .find(|role| role.id == id)
            .ok_or_else(|| GameError::from(Text::new("error.werwolf.unknownRole").arg(id)))
    }

    pub fn team_name(team_id: &str, language: Language) -> String {
        file(language)
            .teams
            .iter()
            .find(|team| team.id == team_id)
            .map_or_else(|| team_id.to_owned(), |team| team.name.clone())
    }

    /// Rollen, die einzeln angekreuzt werden. Dorfbewohner füllen auf, Werwölfe werden gezählt.
    pub fn special(language: Language) -> impl Iterator<Item = &'static Role> {
        file(language)
            .roles
            .iter()
            .filter(|role| role.id != VILLAGER && role.id != WEREWOLF)
    }

    /// Prüft die Auswahl und bringt sie in die feste Reihenfolge der Rollenliste.
    pub fn normalize_special(ids: &[String]) -> GameResult<Vec<String>> {
        if ids.iter().any(|id| special(Language::De).all(|role| &role.id != id)) {
            return Err(GameError::new("error.werwolf.roleNotSelectable"));
        }
        Ok(special(Language::De)
            .filter(|role| ids.contains(&role.id))
            .map(|role| role.id.clone())
            .collect())
    }
}

/// Legt fest, welche Rollen bei wie vielen Spielern im Spiel sind, und teilt sie aus.
pub mod role_distribution {
    use rand::Rng;
    use rand::seq::SliceRandom;

    use crate::error::GameResult;
    use crate::game::GameType;
    use crate::i18n::{Language, Text};

    use super::{Role, roles};

    /// Karten der Spieler in deren Reihenfolge. `leftover` gibt es nur mit Dieb.
    #[derive(Debug)]
    pub struct Deal {
        pub per_player: Vec<&'static Role>,
        pub leftover: Vec<&'static Role>,
    }

    /// Ein Werwolf pro angefangene vier Spieler (4–7 → 1, 8–11 → 2, ...).
    pub fn auto_werewolves(players: usize) -> usize {
        (players / 4).max(1)
    }

    /// `chosen` fehlt, wenn die Anzahl automatisch sein soll.
    pub fn werewolves(players: usize, chosen: Option<usize>) -> usize {
        chosen.unwrap_or_else(|| auto_werewolves(players))
    }

    /// Warum mit dieser Auswahl nicht verteilt werden kann.
    pub fn problem(players: usize, chosen: Option<usize>, special: &[String]) -> Option<Text> {
        let min_players = GameType::Werwolf.min_players();
        if players < min_players {
            return Some(Text::new("hint.werwolf.minPlayers").arg(min_players));
        }
        let cards = werewolves(players, chosen) + special.len();
        (cards > players).then(|| Text::new("hint.werwolf.tooManyRoles").arg(cards).arg(players))
    }

    /// Werwölfe, dann die Sonderrollen, Rest Dorfbewohner. Mit Dieb zwei Dorfbewohner extra.
    pub fn cards_for(players: usize, chosen: Option<usize>, special: &[String]) -> GameResult<Vec<&'static Role>> {
        if let Some(problem) = problem(players, chosen, special) {
            return Err(problem.into());
        }
        let has_thief = special.iter().any(|id| id == roles::THIEF);
        let total = players + if has_thief { roles::THIEF_EXTRA_CARDS } else { 0 };
        let werewolf = roles::by_id(roles::WEREWOLF, Language::De)?;
        let mut cards = vec![werewolf; werewolves(players, chosen)];
        for id in special {
            cards.push(roles::by_id(id, Language::De)?);
        }
        cards.resize(total, roles::by_id(roles::VILLAGER, Language::De)?);
        Ok(cards)
    }

    pub fn deal(players: usize, chosen: Option<usize>, special: &[String], rng: &mut impl Rng) -> GameResult<Deal> {
        let mut per_player = cards_for(players, chosen, special)?;
        per_player.shuffle(rng);
        let leftover = per_player.split_off(players);
        Ok(Deal { per_player, leftover })
    }
}

#[derive(Debug)]
pub struct WerwolfGame {
    players: Vec<PlayerId>,
    game_master: Option<PlayerId>,
    roles: HashMap<PlayerId, &'static Role>,
    leftover: Vec<&'static Role>,
    phase: Phase,
    round: u32,
}

impl WerwolfGame {
    /// `players` sind alle, die eine Rolle bekommen. `game_master` leitet nur und sieht alle Rollen.
    pub(super) fn new(
        players: Vec<PlayerId>,
        game_master: Option<PlayerId>,
        werewolf_count: Option<usize>,
        special_roles: &[String],
        rng: &mut impl Rng,
    ) -> GameResult<Self> {
        let deal = role_distribution::deal(players.len(), werewolf_count, special_roles, rng)?;
        Ok(Self {
            roles: players.iter().cloned().zip(deal.per_player).collect(),
            players,
            game_master,
            leftover: deal.leftover,
            phase: Phase::Night,
            round: 1,
        })
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn round(&self) -> u32 {
        self.round
    }

    pub fn role_of(&self, player: &PlayerId) -> Option<&'static Role> {
        self.roles.get(player).copied()
    }

    pub fn leftover(&self) -> &[&'static Role] {
        &self.leftover
    }

    /// Schaltet zwischen Nacht und Tag um. Hier ist die Stelle für weitere Spielregeln
    /// (Abstimmungen auswerten, Opfer bestimmen, Siegbedingung prüfen).
    pub(super) fn next_phase(&mut self) {
        if self.phase == Phase::Night {
            self.phase = Phase::Day;
        } else {
            self.phase = Phase::Night;
            self.round += 1;
        }
    }

    pub(super) fn view_for(&self, player: &PlayerId, roster: &Roster, language: Language) -> Option<WerwolfView> {
        if self.game_master.as_ref() == Some(player) {
            let overview = self
                .players
                .iter()
                .filter_map(|id| {
                    Some(RoleAssignment {
                        player_id: id.clone(),
                        player_name: name_of(roster, id),
                        role: RoleCard::new(self.role_of(id)?, language),
                    })
                })
                .collect();
            return Some(WerwolfView {
                game_master: true,
                role: None,
                known_wolves: Vec::new(),
                leftover_roles: role_names(&self.leftover, language),
                overview: Some(overview),
            });
        }
        let role = self.role_of(player)?;
        let leftover_roles = if role.id == roles::THIEF {
            role_names(&self.leftover, language)
        } else {
            Vec::new()
        };
        Some(WerwolfView {
            game_master: false,
            role: Some(RoleCard::new(role, language)),
            known_wolves: self.known_wolves(player, role, roster),
            leftover_roles,
            overview: None,
        })
    }

    /// Das Rudel kennt sich gegenseitig, der Günstling kennt das Rudel.
    fn known_wolves(&self, player: &PlayerId, role: &Role, roster: &Roster) -> Vec<String> {
        if !role.wolf_pack && !role.sees_wolf_pack {
            return Vec::new();
        }
        self.players
            .iter()
            .filter(|id| *id != player && self.role_of(id).is_some_and(|r| r.wolf_pack))
            .map(|id| name_of(roster, id))
            .collect()
    }
}

fn role_names(cards: &[&'static Role], language: Language) -> Vec<String> {
    cards
        .iter()
        .map(|card| roles::by_id(&card.id, language).unwrap_or(card).name.clone())
        .collect()
}
