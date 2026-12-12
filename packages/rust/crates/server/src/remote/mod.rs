//! Remote access. This server opens a WebSocket link to a relay, and a web
//! page outside the LAN runs an action through the relay. The relay knows no
//! action: this server decides. `docs/remote.md` gives the protocol.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use axum::Router;
use serde::Serialize;
use serde_json::json;
use tokio::task::AbortHandle;

use crate::events::Events;
use crate::inproc::Api;
use crate::server;

mod action;
mod guard;
#[cfg(test)]
mod guard_tests;
mod link;
#[cfg(test)]
mod players_tests;
mod routes;
mod run;
#[cfg(test)]
mod tests;

pub(crate) use action::{Settings, check};
pub(crate) use routes::routes;

/// The `client` of the events that a remote action causes.
pub(crate) const REMOTE: &str = "remote";

/// The state of the link, for the page of Studio and `/api/events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Status {
    /// Switched off, or no identifier or key.
    Off,
    Connecting,
    Online,
    /// The link failed and opens again after a delay.
    Offline {
        error: String,
    },
    /// The relay does not know the identifier and the key.
    Refused,
    /// The same identifier opened a link from another server.
    Replaced,
    /// The relay did not understand this server.
    Rejected {
        error: String,
    },
}

#[derive(Debug)]
pub(crate) struct Remote {
    store: Arc<server::Store>,
    events: Events,
    app: OnceLock<Router>,
    /// `false` in the router of the tests: the link never opens.
    serving: bool,
    status: Mutex<Status>,
    task: Mutex<Option<AbortHandle>>,
    /// A link that a restart replaced writes no status.
    generation: AtomicU64,
    guard: guard::Guard,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Remote {
    pub(crate) fn new(store: Arc<server::Store>, events: Events, serving: bool) -> Self {
        Self {
            store,
            events,
            app: OnceLock::new(),
            serving,
            status: Mutex::new(Status::Off),
            task: Mutex::new(None),
            generation: AtomicU64::new(0),
            guard: guard::Guard::default(),
        }
    }

    pub(crate) fn set_app(&self, app: Router) {
        // Set once, by `crate::routes`.
        let _ = self.app.set(app);
    }

    pub(crate) fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    fn settings(&self) -> Settings {
        self.store.get().settings.remote.clone()
    }

    fn set_status(&self, generation: u64, status: &Status) {
        if self.generation.load(Ordering::SeqCst) != generation {
            return;
        }
        let mut current = lock(&self.status);
        if *current == *status {
            return;
        }
        current.clone_from(status);
        drop(current);
        self.events
            .publish("remote", json!({ "status": status }), None);
        match status {
            Status::Online => self.verify(true),
            Status::Refused => self.verify(false),
            _ => {}
        }
    }

    /// Keeps in `server.json` whether the relay accepts the studio ID and the
    /// key.
    fn verify(&self, verified: bool) {
        if self.settings().verified == verified {
            return;
        }
        let (store, events) = (Arc::clone(&self.store), self.events.clone());
        tokio::task::spawn_blocking(move || {
            let changed = store.changed(|server| server.settings.remote.verified = verified);
            if matches!(changed, Ok(Some(_))) {
                events.publish("changed", json!({ "what": "remote" }), None);
            }
        });
    }

    /// An action that went away loses its limits.
    pub(crate) fn tidy(&self) {
        let settings = self.settings();
        let ids: Vec<&str> = settings.actions.iter().map(|a| a.id.as_str()).collect();
        self.guard.keep(&ids);
    }

    /// Closes the link, and opens a new one when the settings allow it.
    pub(crate) fn restart(self: &Arc<Self>) {
        if let Some(task) = lock(&self.task).take() {
            task.abort();
        }
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        self.tidy();
        let settings = self.settings();
        let app = self.app.get().cloned();
        let ready = settings.enabled && settings.credentials().is_some();
        let (true, true, Some(app)) = (ready, self.serving, app) else {
            self.set_status(generation, &Status::Off);
            return;
        };
        self.set_status(generation, &Status::Connecting);
        let remote = Arc::clone(self);
        let task = tokio::spawn(link::keep(
            remote,
            generation,
            settings,
            Api {
                app,
                client: REMOTE,
                origin: None,
            },
        ));
        *lock(&self.task) = Some(task.abort_handle());
    }
}
