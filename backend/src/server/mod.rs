//! Die Netzwerkschicht: `/ws` für die Handys, `/health` für Render und zum Aufwecken.

mod guard;
mod hub;
mod message;
mod socket;

use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use axum::Router;
use axum::http::{HeaderValue, Method};
use axum::routing::{any, get};
use tokio::net::TcpListener;
use tokio::time::{MissedTickBehavior, interval, sleep, timeout};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tracing::warn;

use crate::clock::{Clock, SystemClock};
use crate::config::Config;

use self::hub::{Hub, Timer};

const CLEANUP_EVERY: Duration = Duration::from_mins(10);
/// So lange dürfen offene Verbindungen beim Herunterfahren brauchen.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
struct AppState {
    config: Arc<Config>,
    clock: Arc<dyn Clock>,
    /// Ein Schloss für alle Räume: Jede Aktion dauert nur Mikrosekunden und wartet nie auf das Netz.
    hub: Arc<Mutex<Hub>>,
    shutdown: CancellationToken,
    tracker: TaskTracker,
}

impl AppState {
    /// Nach einem Panic in einer Verbindung laufen die anderen weiter.
    fn hub(&self) -> MutexGuard<'_, Hub> {
        self.hub.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn schedule(&self, timer: Timer) {
        let state = self.clone();
        tokio::spawn(async move {
            let mut next = Some(timer);
            while let Some(timer) = next {
                // Die Uhr des Rechners entscheidet. Weckt der Zeitgeber zu früh, wird weitergewartet.
                while let Ok(wait) = (timer.at - state.clock.now()).to_std()
                    && !wait.is_zero()
                {
                    tokio::select! {
                        () = state.shutdown.cancelled() => return,
                        () = sleep(wait) => {}
                    }
                }
                next = state.hub().expire(&timer);
            }
        });
    }

    async fn clean_up_rooms(self) {
        let mut ticks = interval(CLEANUP_EVERY);
        ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                () = self.shutdown.cancelled() => return,
                _ = ticks.tick() => self.hub().remove_idle_rooms(),
            }
        }
    }
}

fn router(state: AppState) -> Router {
    let config = Arc::clone(&state.config);
    let cors = CorsLayer::new()
        .allow_methods([Method::GET])
        .allow_origin(AllowOrigin::predicate(move |origin: &HeaderValue, _| {
            origin.to_str().is_ok_and(|origin| config.allows_origin(origin))
        }));
    Router::new()
        .route("/health", get(|| async { "ok" }).layer(cors))
        .route("/ws", any(socket::upgrade))
        .with_state(state)
}

/// Bedient Anfragen, bis `shutdown` ausgelöst wird. Dann werden die Verbindungen ordentlich geschlossen.
pub async fn serve(listener: TcpListener, config: Config, shutdown: CancellationToken) -> io::Result<()> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let state = AppState {
        hub: Arc::new(Mutex::new(Hub::new(&config, Arc::clone(&clock)))),
        config: Arc::new(config),
        clock,
        shutdown: shutdown.clone(),
        tracker: TaskTracker::new(),
    };
    let tracker = state.tracker.clone();
    tokio::spawn(state.clone().clean_up_rooms());
    let app = router(state).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown.cancelled_owned())
        .await?;
    tracker.close();
    if timeout(SHUTDOWN_TIMEOUT, tracker.wait()).await.is_err() {
        warn!(open = tracker.len(), "Verbindungen beim Beenden noch offen");
    }
    Ok(())
}
