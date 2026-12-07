//! The state of the player as the routes, the preview and `/api/events`
//! see it.

use axum::body::Bytes;
use serde_json::{Value, json};

use super::engine::{Fault, Frame, encode};
use super::{Inner, Player};

impl Player {
    pub(crate) fn state(&self) -> Value {
        describe(&self.inner())
    }

    /// The track that is loaded. `None` for a scene with no track.
    pub(crate) fn track(&self) -> Option<String> {
        self.inner().loaded.as_ref().and_then(|l| l.track.clone())
    }

    /// Sends the state to the preview and to `/api/events`.
    pub(super) fn publish(&self, inner: &Inner, client: Option<&str>) -> Value {
        let state = describe(inner);
        if self.states.receiver_count() > 0 {
            self.states.send(state.to_string().into()).ok();
        }
        self.events.publish("player", state.clone(), client);
        state
    }

    /// Encodes `frame` for the preview. Does nothing with no preview open.
    pub(super) fn send(&self, frame: &Frame) {
        if self.frames.receiver_count() > 0 {
            self.frames.send(Bytes::from(encode(frame))).ok();
        }
    }
}

/// Keeps one fault per light and effect: a light that fails on each frame
/// shows once, with its last error. Answers `true` when `faults` changed.
pub(super) fn merge(faults: &mut Vec<Fault>, new: Vec<Fault>) -> bool {
    let mut changed = false;
    for fault in new {
        let same = |f: &&mut Fault| f.light == fault.light && f.effect == fault.effect;
        match faults.iter_mut().find(same) {
            Some(old) if *old == fault => {}
            Some(old) => {
                *old = fault;
                changed = true;
            }
            None => {
                faults.push(fault);
                changed = true;
            }
        }
    }
    changed
}

pub(super) fn describe(inner: &Inner) -> Value {
    let session = inner.session.as_ref();
    let loaded = inner.loaded.as_ref();
    json!({
        "state": inner.status,
        "t": session.map_or(0.0, |s| s.position()),
        "duration": session.map(|s| s.duration()),
        "track": loaded.map(|l| &l.track),
        "scene": loaded.and_then(|l| l.scene.as_ref()),
        "room": loaded.and_then(|l| l.room.as_ref()),
        "repeat": loaded.is_some_and(|l| l.repeat),
        "output": inner.output,
        "faults": inner.faults,
        "under": inner.under.as_ref().map(|u| &u.track),
    })
}
