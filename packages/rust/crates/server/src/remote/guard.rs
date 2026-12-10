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
    /// The runs of timed actions in progress.
    timed: HashSet<String>,
    /// The start of the last run of any action.
    last: Option<Instant>,
}

/// The limits of all the actions, from the settings of remote access. The
/// limits of an action win: `single` off on the action, or a pause of 1 to
/// `pause - 1` minutes, sets the limit of all the actions aside for it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Limits {
    /// While a timed action plays, no other action starts.
    pub(crate) single: bool,
    /// Minutes from the start of any run to the next start.
    pub(crate) pause: u32,
}

impl Limits {
    /// A pause of 0 on the action keeps the pause of all the actions.
    const fn pause_for(self, action: &Action) -> u32 {
        if action.pause > 0 && action.pause < self.pause {
            0
        } else {
            self.pause
        }
    }
}

/// Seconds until `minutes` after `started`, or `None` when they passed.
fn left(started: Instant, minutes: u32, now: Instant) -> Option<u64> {
    let ready = started + Duration::from_secs(u64::from(minutes) * 60);
    let left = ready
        .checked_duration_since(now)
        .filter(|left| !left.is_zero())?;
    Some(left.as_secs() + u64::from(left.subsec_nanos() > 0))
}

/// What the server knows when a run asks to start.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Load {
    /// `false` for an action that ends when the lights answer: the limits of
    /// one run at a time do not apply to it.
    pub(crate) timed: bool,
    /// The player plays what the action started.
    pub(crate) playing: bool,
    /// The player plays a show, whatever started it.
    pub(crate) busy: bool,
    pub(crate) all: Limits,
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
        let mut inner = lock(&self.inner);
        inner.running.remove(&self.id);
        inner.timed.remove(&self.id);
    }
}

fn lock(inner: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    inner.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Guard {
    pub(crate) fn admit(
        &self,
        action: &Action,
        load: Load,
        now: Instant,
    ) -> Result<Ticket, Refusal> {
        let mut inner = lock(&self.0);
        let own = inner
            .started
            .get(&action.id)
            .and_then(|started| left(*started, action.pause, now));
        let all = inner
            .last
            .and_then(|started| left(started, load.all.pause_for(action), now));
        if let Some(seconds) = own.max(all) {
            return Err(Refusal::Pause(seconds));
        }
        let running = inner.running.contains(&action.id);
        if load.timed && action.single && (running || load.playing) {
            return Err(Refusal::Busy);
        }
        if load.all.single && action.single && (!inner.timed.is_empty() || load.busy) {
            return Err(Refusal::Busy);
        }
        inner.started.insert(action.id.clone(), now);
        inner.last = Some(now);
        inner.running.insert(action.id.clone());
        if load.timed {
            inner.timed.insert(action.id.clone());
        }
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
