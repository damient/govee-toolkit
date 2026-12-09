//! The limits of each action: one run at a time, and a pause between two
//! starts. The server keeps them in memory, so a restart clears them.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::action::Action;

#[derive(Debug, Clone, Default)]
pub(crate) struct Guard(Arc<Mutex<Inner>>);

#[derive(Debug, Default)]
struct Inner {
    started: HashMap<String, Instant>,
    running: HashSet<String>,
}

/// Why the server does not start a run. The web page shows the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    Unknown,
    Busy,
    /// Seconds until the next start.
    Pause(u64),
}

impl Refusal {
    pub(crate) fn data(&self) -> Value {
        match self {
            Self::Unknown => json!({ "state": "refused", "reason": "unknown" }),
            Self::Busy => json!({ "state": "refused", "reason": "busy" }),
            Self::Pause(seconds) => {
                json!({ "state": "refused", "reason": "cooldown", "retry_after": seconds })
            }
        }
    }
}

/// A run that holds its action. The drop frees it.
#[derive(Debug)]
pub(crate) struct Ticket {
    inner: Arc<Mutex<Inner>>,
    id: String,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        lock(&self.inner).running.remove(&self.id);
    }
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Guard {
    /// `playing` is `true` when the player plays what the action started.
    /// `timed` is `false` for an action that ends when the lights answer:
    /// `single` does not apply to it.
    pub(crate) fn admit(
        &self,
        action: &Action,
        timed: bool,
        playing: bool,
        now: Instant,
    ) -> Result<Ticket, Refusal> {
        let mut inner = lock(&self.0);
        let pause = Duration::from_secs(u64::from(action.pause) * 60);
        if let Some(started) = inner.started.get(&action.id) {
            let ready = *started + pause;
            if ready > now {
                let left = ready - now;
                let seconds = left.as_secs() + u64::from(left.subsec_nanos() > 0);
                return Err(Refusal::Pause(seconds));
            }
        }
        let running = inner.running.contains(&action.id);
        if action.single && timed && (running || playing) {
            return Err(Refusal::Busy);
        }
        inner.started.insert(action.id.clone(), now);
        inner.running.insert(action.id.clone());
        Ok(Ticket {
            inner: Arc::clone(&self.0),
            id: action.id.clone(),
        })
    }

    /// After a change of the actions: an id that went away loses its limits.
    pub(crate) fn keep(&self, ids: &[&str]) {
        lock(&self.0)
            .started
            .retain(|id, _| ids.contains(&id.as_str()));
    }
}
