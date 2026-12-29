use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use tracing::warn;

use crate::clock::Clock;
use crate::config::RateLimit;

const WINDOW: Duration = Duration::from_secs(1);

/// Bremst eine einzelne Verbindung, die sich wie ein Skript verhält: zu viele Nachrichten pro Sekunde
/// oder zu viele Raumcodes, die es nicht gibt (Raten fremder Räume). Ein Treffer setzt nichts zurück, sonst
/// rät ein Skript endlos weiter, indem es zwischendurch in den eigenen Raum zurückkehrt.
#[derive(Debug)]
pub(super) struct ConnectionGuard {
    max_messages_per_second: u32,
    max_unknown_codes: u32,
    window_start: Instant,
    messages_in_window: u32,
    unknown_codes: u32,
}

impl ConnectionGuard {
    pub(super) fn new(max_messages_per_second: u32, max_unknown_codes: u32, now: Instant) -> Self {
        Self {
            max_messages_per_second,
            max_unknown_codes,
            window_start: now,
            messages_in_window: 0,
            unknown_codes: 0,
        }
    }

    /// `false`: In dieser Sekunde kamen schon zu viele Nachrichten.
    pub(super) fn allow_message(&mut self, now: Instant) -> bool {
        if now.duration_since(self.window_start) >= WINDOW {
            self.window_start = now;
            self.messages_in_window = 0;
        }
        self.messages_in_window = self.messages_in_window.saturating_add(1);
        self.messages_in_window <= self.max_messages_per_second
    }

    /// `false`: Das war ein Raumcode zu viel, der nicht existiert.
    pub(super) fn allow_unknown_code(&mut self) -> bool {
        self.unknown_codes = self.unknown_codes.saturating_add(1);
        self.unknown_codes < self.max_unknown_codes
    }
}

/// Kontingent pro Adresse, das sich mit der Zeit wieder füllt. Ohne bekannte Adresse gilt es nicht, sonst
/// teilten sich hinter einem falsch eingestellten Proxy alle Spieler eins.
#[derive(Debug)]
pub(super) struct AddressBudget {
    rate: RateLimit,
    /// Wann das Kontingent einer Adresse wieder ganz voll ist.
    full_again: HashMap<String, Instant>,
}

impl AddressBudget {
    pub(super) fn new(rate: RateLimit) -> Self {
        Self {
            rate,
            full_again: HashMap::new(),
        }
    }

    pub(super) fn is_exhausted(&self, address: Option<&str>, now: Instant) -> bool {
        let last_attempt = self.rate.refill * self.rate.limit.saturating_sub(1);
        address
            .and_then(|address| self.full_again.get(address))
            .is_some_and(|full_again| full_again.saturating_duration_since(now) > last_attempt)
    }

    pub(super) fn spend(&mut self, address: Option<&str>, amount: u32, now: Instant) {
        if let Some(address) = address {
            let full_again = self.full_again.entry(address.to_owned()).or_insert(now);
            *full_again = (*full_again).max(now) + self.rate.refill * amount;
        }
    }

    /// Vergisst Adressen, deren Kontingent wieder voll ist.
    pub(super) fn forget_full(&mut self, now: Instant) {
        self.full_again.retain(|_, full_again| *full_again > now);
    }
}

/// Wie viel der Server heute noch senden darf, damit er im Gratis-Kontingent von Render bleibt. Der Zähler
/// liegt nur im Speicher und fängt nach einem Neustart bei null an (docs/entscheidungen.md, Abschnitt 4.6).
#[derive(Debug)]
pub(super) struct DailySendBudget {
    clock: Arc<dyn Clock>,
    limit: u64,
    day: NaiveDate,
    used: u64,
}

impl DailySendBudget {
    pub(super) fn new(clock: Arc<dyn Clock>, limit_mb: u32) -> Self {
        Self {
            day: clock.now().date_naive(),
            clock,
            limit: u64::from(limit_mb) * 1_000_000,
            used: 0,
        }
    }

    pub(super) fn is_exhausted(&self) -> bool {
        self.day == self.clock.now().date_naive() && self.used >= self.limit
    }

    pub(super) fn spend(&mut self, bytes: u32) {
        let today = self.clock.now().date_naive();
        if self.day != today {
            self.day = today;
            self.used = 0;
        }
        let had_some_left = self.used < self.limit;
        self.used += u64::from(bytes);
        if had_some_left && self.used >= self.limit {
            warn!("Tageslimit fürs Senden erreicht, bis Mitternacht (UTC) ist kein Online-Spiel mehr möglich");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zu_viele_nachrichten_in_einer_sekunde_werden_abgelehnt() {
        let now = Instant::now();
        let mut guard = ConnectionGuard::new(3, 10, now);
        assert!(guard.allow_message(now));
        assert!(guard.allow_message(now));
        assert!(guard.allow_message(now));
        assert!(!guard.allow_message(now));
    }

    #[test]
    fn naechste_sekunde_darf_wieder_gesendet_werden() {
        let now = Instant::now();
        let mut guard = ConnectionGuard::new(2, 10, now);
        guard.allow_message(now);
        guard.allow_message(now);
        assert!(!guard.allow_message(now));
        assert!(guard.allow_message(now + WINDOW));
    }

    #[test]
    fn raten_von_raumcodes_wird_gestoppt() {
        let mut guard = ConnectionGuard::new(20, 3, Instant::now());
        assert!(guard.allow_unknown_code());
        assert!(guard.allow_unknown_code());
        assert!(!guard.allow_unknown_code());
    }

    #[test]
    fn das_kontingent_einer_adresse_fuellt_sich_langsam_wieder() {
        let now = Instant::now();
        let refill = Duration::from_secs(10);
        let mut budget = AddressBudget::new(RateLimit { limit: 2, refill });
        budget.spend(Some("a"), 1, now);
        assert!(!budget.is_exhausted(Some("a"), now));
        budget.spend(Some("a"), 1, now);
        assert!(budget.is_exhausted(Some("a"), now));
        assert!(!budget.is_exhausted(Some("b"), now));
        assert!(!budget.is_exhausted(Some("a"), now + refill));
        budget.spend(Some("a"), 1, now + refill);
        assert!(budget.is_exhausted(Some("a"), now + refill));
    }

    #[test]
    fn ohne_adresse_gibt_es_kein_kontingent() {
        let now = Instant::now();
        let mut budget = AddressBudget::new(RateLimit {
            limit: 1,
            refill: WINDOW,
        });
        budget.spend(None, 1, now);
        assert!(!budget.is_exhausted(None, now));
    }

    #[test]
    fn adressen_werden_nur_so_lange_wie_noetig_gemerkt() {
        let now = Instant::now();
        let mut budget = AddressBudget::new(RateLimit {
            limit: 5,
            refill: WINDOW,
        });
        budget.spend(Some("a"), 1, now);
        budget.forget_full(now);
        assert_eq!(budget.full_again.len(), 1);
        budget.forget_full(now + WINDOW);
        assert!(budget.full_again.is_empty());
    }
}
