use std::sync::{Arc, Mutex, PoisonError};

use chrono::NaiveDate;
use chrono_tz::America::Los_Angeles;
use serde::Serialize;

use crate::clock::{Clock, SystemClock};

/// Woher die Straßenbilder einer Geo-Bingo-Runde kommen. Alle in der Runde nutzen dieselbe Quelle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum StreetViewSource {
    Google,
    Mapillary,
}

impl StreetViewSource {
    /// Ob die App ein Bild mit dieser ID aus dieser Quelle anzeigen kann.
    pub(super) fn accepts(self, id: &str) -> bool {
        match self {
            // Panorama-IDs bestehen aus Buchstaben, Ziffern, `-` und `_`
            Self::Google => {
                (10..=100).contains(&id.len())
                    && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            }
            // Bild-IDs sind Zahlen
            Self::Mapillary => (1..=20).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit()),
        }
    }
}

#[derive(Debug, Default)]
struct Usage {
    day: Option<NaiveDate>,
    used: u32,
}

/// Tageslimit für Google Street View, gemeinsam für alle Räume. Google rechnet jeden neu geöffneten
/// Viewer ab. Der Zähler liegt nur im Speicher und fängt nach einem Neustart bei null an, die übrigen
/// Sicherungen stehen in docs/entscheidungen.md.
#[derive(Debug)]
pub struct StreetViewBudget {
    clock: Arc<dyn Clock>,
    daily_limit: u32,
    usage: Mutex<Usage>,
}

impl StreetViewBudget {
    /// `daily_limit` 0 heißt: Google ist aus, alle Runden laufen mit Mapillary.
    pub fn new(clock: Arc<dyn Clock>, daily_limit: u32) -> Self {
        Self {
            clock,
            daily_limit,
            usage: Mutex::default(),
        }
    }

    pub fn enabled(&self) -> bool {
        self.daily_limit > 0
    }

    /// Bucht `viewers` neue Viewer, aber nur, wenn alle heute noch ins Limit passen.
    pub fn reserve(&self, viewers: u32) -> bool {
        if !self.enabled() {
            return false;
        }
        self.with_today(|usage| {
            let total = usage
                .used
                .checked_add(viewers)
                .filter(|total| *total <= self.daily_limit);
            if let Some(total) = total {
                usage.used = total;
            }
            total.is_some()
        })
    }

    pub fn used_today(&self) -> u32 {
        self.with_today(|usage| usage.used)
    }

    /// Google setzt die Tageskontingente um Mitternacht pazifischer Zeit zurück, also hier auch.
    fn with_today<T>(&self, action: impl FnOnce(&mut Usage) -> T) -> T {
        let today = self.clock.now().with_timezone(&Los_Angeles).date_naive();
        let mut usage = self.usage.lock().unwrap_or_else(PoisonError::into_inner);
        if usage.day != Some(today) {
            *usage = Usage {
                day: Some(today),
                used: 0,
            };
        }
        action(&mut usage)
    }
}

impl Default for StreetViewBudget {
    /// Ohne Google.
    fn default() -> Self {
        Self::new(Arc::new(SystemClock), 0)
    }
}
