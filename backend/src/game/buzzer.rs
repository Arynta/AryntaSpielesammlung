//! Buzzer: Die Spieler drücken, die Spielleitung sieht die Reihenfolge und gibt wieder frei. Mit Lock-out
//! ist nach dem ersten Druck für alle anderen Schluss, ohne darf jeder einmal drücken. Die Zeit misst der
//! Server, weil man den Uhren der Handys nicht trauen kann.

use chrono::{DateTime, Utc};

use crate::error::{GameError, GameResult};

use super::player::PlayerId;
use super::{BuzzerPress, BuzzerView};

#[derive(Debug)]
struct Press {
    player: PlayerId,
    at: DateTime<Utc>,
}

#[derive(Debug)]
pub struct BuzzerGame {
    participants: Vec<PlayerId>,
    lockout: bool,
    presses: Vec<Press>,
    /// Zählt die Freigaben, damit alle sehen, bei welcher Frage man ist.
    question: u32,
}

impl BuzzerGame {
    pub(super) fn new(participants: Vec<PlayerId>, lockout: bool) -> Self {
        Self {
            participants,
            lockout,
            presses: Vec::new(),
            question: 1,
        }
    }

    pub fn round(&self) -> u32 {
        self.question
    }

    /// Wer zu spät oder doppelt drückt, wird ignoriert: Das ist beim Buzzern normal und kein Fehler.
    pub(super) fn press(&mut self, player: &PlayerId, now: DateTime<Utc>) -> GameResult {
        if !self.participants.contains(player) {
            return Err(GameError::new("error.buzzer.gameMasterHasNone"));
        }
        if self.can_press(player) {
            self.presses.push(Press {
                player: player.clone(),
                at: now,
            });
        }
        Ok(())
    }

    pub(super) fn release(&mut self) {
        self.presses.clear();
        self.question += 1;
    }

    pub(super) fn view_for(&self, player: &PlayerId, is_host: bool) -> BuzzerView {
        let first = self.presses.first().map(|p| p.at);
        let order: Vec<BuzzerPress> = self
            .presses
            .iter()
            .zip(1..)
            .map(|(press, rank)| BuzzerPress {
                player_id: press.player.clone(),
                rank,
                offset_ms: first.map_or(0, |first| (press.at - first).num_milliseconds()),
            })
            .collect();
        let your_rank = order.iter().find(|p| &p.player_id == player).map(|p| p.rank);
        BuzzerView {
            lockout: self.lockout,
            presses: if is_host { order } else { Vec::new() },
            your_rank,
            can_press: self.can_press(player),
        }
    }

    fn can_press(&self, player: &PlayerId) -> bool {
        let pressed = self.presses.iter().any(|p| &p.player == player);
        let locked_out = self.lockout && !self.presses.is_empty();
        self.participants.contains(player) && !pressed && !locked_out
    }
}
