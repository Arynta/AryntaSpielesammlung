use std::time::{Duration, Instant};

const WINDOW: Duration = Duration::from_secs(1);

/// Bremst eine einzelne Verbindung, die sich wie ein Skript verhält: zu viele Nachrichten pro Sekunde
/// oder zu viele Raumcodes hintereinander, die es nicht gibt (Raten fremder Räume).
#[derive(Debug)]
pub(super) struct ConnectionGuard {
    max_messages_per_second: u32,
    max_unknown_codes: u32,
    window_start: Instant,
    messages_in_window: u32,
    unknown_codes_in_a_row: u32,
}

impl ConnectionGuard {
    pub(super) fn new(max_messages_per_second: u32, max_unknown_codes: u32, now: Instant) -> Self {
        Self {
            max_messages_per_second,
            max_unknown_codes,
            window_start: now,
            messages_in_window: 0,
            unknown_codes_in_a_row: 0,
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
        self.unknown_codes_in_a_row = self.unknown_codes_in_a_row.saturating_add(1);
        self.unknown_codes_in_a_row < self.max_unknown_codes
    }

    /// Wer einen Raum gefunden hat, darf wieder von vorne raten (z. B. nach einem Tippfehler).
    pub(super) fn joined(&mut self) {
        self.unknown_codes_in_a_row = 0;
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
    fn nach_einem_treffer_beginnt_das_zaehlen_neu() {
        let mut guard = ConnectionGuard::new(20, 3, Instant::now());
        guard.allow_unknown_code();
        guard.allow_unknown_code();
        guard.joined();
        assert!(guard.allow_unknown_code());
        assert!(guard.allow_unknown_code());
    }
}
