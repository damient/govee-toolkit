//! `/api/player`: one player per server. The state machine lives here, the
//! routes in `routes.rs`, the preview in `ws.rs`, and the engine behind the
//! traits of `engine.rs`.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

use crate::events::Events;

mod audio;
mod commands;
mod cues;
#[cfg(test)]
mod cues_tests;
#[cfg(feature = "audio")]
mod decode;
mod edit;
#[cfg(test)]
mod edit_tests;
pub(crate) mod engine;
mod lan;
mod layer;
#[cfg(test)]
mod layer_tests;
mod lights;
mod listen;
mod routes;
#[cfg(test)]
mod session_tests;
#[cfg(feature = "audio")]
mod speaker;
mod stage;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod timed_tests;
mod ws;

pub(crate) use engine::Engine;
use engine::{Fault, Frame, Output, Session, encode};
pub(crate) use routes::{Sources, routes};
pub(crate) use stage::{Hardware, Stage};

/// The duration of an audio file, in seconds.
///
/// # Errors
///
/// The file does not decode, or this build has no audio output.
pub(crate) fn audio_duration(path: &std::path::Path) -> Result<f64, String> {
    #[cfg(feature = "audio")]
    return decode::duration(path);
    #[cfg(not(feature = "audio"))]
    {
        let _ = path;
        Err("this build reads no audio: import the track with its `music.json`".to_owned())
    }
}

/// 30 frames a second at most.
const FRAME: Duration = Duration::from_micros(33_334);

/// During a pause, the lights get the held frame again at this interval,
/// so that each stream stays armed. A device disarms its stream after about
/// 60 s with no frame, as seen on the lights of the room (not a measurement
/// of one model).
const KEEP: Duration = Duration::from_secs(20);

/// A preview reader that falls this many frames behind skips them.
const FRAMES: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
    /// Nothing is loaded.
    #[default]
    Empty,
    Stopped,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Loaded {
    /// `None` for a scene with no track.
    pub(crate) track: Option<String>,
    /// `None` when the track plays alone.
    pub(crate) scene: Option<String>,
    pub(crate) room: Option<String>,
    /// The track starts again at its end.
    pub(crate) repeat: bool,
}

#[derive(Debug, Default)]
struct Inner {
    session: Option<Box<dyn Session>>,
    status: Status,
    loaded: Option<Loaded>,
    output: Output,
    faults: Vec<Fault>,
    ticker: Option<JoinHandle<()>>,
    /// A track alone under a scene with no track.
    under: Option<layer::Under>,
}

impl Inner {
    fn halt(&mut self) {
        if let Some(ticker) = self.ticker.take() {
            ticker.abort();
        }
    }
}

/// Why a command of the player is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    NotLoaded,
    Invalid(String),
}

#[derive(Debug)]
pub(crate) struct Player {
    engine: Arc<dyn Engine>,
    inner: Mutex<Inner>,
    /// The JSON state, for the preview.
    states: broadcast::Sender<Arc<str>>,
    /// The encoded frames, for the preview.
    frames: broadcast::Sender<Arc<[u8]>>,
    events: Events,
}

impl Player {
    pub(crate) fn new(engine: Arc<dyn Engine>, events: Events) -> Self {
        Self {
            engine,
            inner: Mutex::new(Inner::default()),
            states: broadcast::channel(FRAMES).0,
            frames: broadcast::channel(FRAMES).0,
            events,
        }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn engine(&self) -> Arc<dyn Engine> {
        Arc::clone(&self.engine)
    }

    pub(crate) fn state(&self) -> Value {
        describe(&self.inner())
    }

    /// Sends the state to the preview and to `/api/events`.
    fn publish(&self, inner: &Inner, client: Option<&str>) -> Value {
        let state = describe(inner);
        self.states.send(Arc::from(state.to_string())).ok();
        self.events.publish("player", state.clone(), client);
        state
    }

    fn send(&self, frame: &Frame) {
        self.frames.send(Arc::from(encode(frame))).ok();
    }

    /// Replaces what is loaded. The old session stops first.
    pub(crate) fn load(
        &self,
        session: Box<dyn Session>,
        loaded: Loaded,
        client: Option<&str>,
    ) -> Value {
        let mut inner = self.inner();
        inner.halt();
        if let Some(old) = inner.session.as_mut() {
            old.stop();
        }
        inner.drop_under();
        inner.session = Some(session);
        inner.loaded = Some(loaded);
        inner.status = Status::Stopped;
        inner.faults.clear();
        self.publish(&inner, client)
    }

    pub(crate) fn play(self: &Arc<Self>, client: Option<&str>) -> Result<Value, Refused> {
        let mut inner = self.inner();
        if inner.status != Status::Playing {
            let output = inner.output;
            let session = inner.session.as_mut().ok_or(Refused::NotLoaded)?;
            let mut faults = session.play(output);
            faults.extend(inner.play_under());
            merge(&mut inner.faults, faults);
            inner.status = Status::Playing;
            inner.halt();
            inner.ticker = Some(self.ticker(FRAME, Self::tick));
        }
        Ok(self.publish(&inner, client))
    }

    pub(crate) fn pause(self: &Arc<Self>, client: Option<&str>) -> Result<Value, Refused> {
        let mut inner = self.inner();
        let playing = inner.status == Status::Playing;
        let session = inner.session.as_mut().ok_or(Refused::NotLoaded)?;
        if playing {
            session.pause();
            inner.pause_under();
            inner.status = Status::Paused;
            inner.halt();
            inner.ticker = Some(self.ticker(KEEP, Self::keep));
        }
        Ok(self.publish(&inner, client))
    }

    /// The preview gets the frame at 0: it held the last frame before.
    pub(crate) fn stop(&self, client: Option<&str>) -> Result<Value, Refused> {
        let mut inner = self.inner();
        inner.halt();
        let session = inner.session.as_mut().ok_or(Refused::NotLoaded)?;
        session.stop();
        let frame = session.frame();
        self.send(&frame);
        inner.drop_under();
        inner.status = Status::Stopped;
        Ok(self.publish(&inner, client))
    }

    /// Out of the duration is an error, not a clamp.
    pub(crate) fn seek(&self, t: f64, client: Option<&str>) -> Result<Value, Refused> {
        let mut inner = self.inner();
        let playing = inner.status == Status::Playing;
        let session = inner.session.as_mut().ok_or(Refused::NotLoaded)?;
        let duration = session.duration();
        if !(t.is_finite() && (0.0..=duration).contains(&t)) {
            return Err(Refused::Invalid(format!(
                "`t` must be from 0 to {duration} seconds"
            )));
        }
        session.seek(t);
        if !playing {
            let frame = session.frame();
            self.send(&frame);
        }
        Ok(self.publish(&inner, client))
    }

    /// A key that `change` leaves out keeps its value.
    pub(crate) fn output(&self, change: OutputChange, client: Option<&str>) -> Value {
        let mut inner = self.inner();
        let output = Output {
            lights: change.lights.unwrap_or(inner.output.lights),
            audio: change.audio.unwrap_or(inner.output.audio),
        };
        inner.output = output;
        if inner.status == Status::Playing
            && let Some(session) = inner.session.as_mut()
        {
            let mut faults = session.output(output);
            faults.extend(inner.output_under(output));
            merge(&mut inner.faults, faults);
        }
        self.publish(&inner, client)
    }

    /// Calls `step` each `period` until it answers `false`.
    fn ticker(self: &Arc<Self>, period: Duration, step: fn(&Self) -> bool) -> JoinHandle<()> {
        let player: Weak<Self> = Arc::downgrade(self);
        tokio::spawn(async move {
            // The first tick waits a period: the lights hold the last frame
            // already.
            let mut interval =
                tokio::time::interval_at(tokio::time::Instant::now() + period, period);
            interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                interval.tick().await;
                match player.upgrade() {
                    Some(player) if step(&player) => {}
                    _ => break,
                }
            }
        })
    }

    /// Sends the held frame to the lights again. Answers `false` out of a
    /// pause.
    fn keep(&self) -> bool {
        let mut inner = self.inner();
        if inner.status != Status::Paused {
            return false;
        }
        let Some(session) = inner.session.as_mut() else {
            return false;
        };
        session.frame();
        let faults = session.faults();
        if merge(&mut inner.faults, faults) {
            self.publish(&inner, None);
        }
        true
    }

    /// One frame. Answers `false` when the playback ended.
    fn tick(&self) -> bool {
        let mut inner = self.inner();
        if inner.status != Status::Playing {
            return false;
        }
        let Some(session) = inner.session.as_mut() else {
            return false;
        };
        let frame = session.frame();
        let mut faults = session.faults();
        let ended = session.ended();
        faults.extend(inner.tick_under());
        if ended && inner.promote() {
            self.send(&frame);
            merge(&mut inner.faults, faults);
            self.publish(&inner, None);
            return true;
        }
        let Some(session) = inner.session.as_mut() else {
            return false;
        };
        if ended {
            session.stop();
        }
        let repeat = inner.loaded.as_ref().is_some_and(|l| l.repeat);
        if ended && repeat {
            let output = inner.output;
            if let Some(session) = inner.session.as_mut() {
                faults.extend(session.play(output));
            }
            self.send(&frame);
            if merge(&mut inner.faults, faults) {
                self.publish(&inner, None);
            }
            return true;
        }
        self.send(&frame);
        let changed = merge(&mut inner.faults, faults) || ended;
        if ended {
            inner.status = Status::Stopped;
            inner.ticker = None;
        }
        if changed {
            self.publish(&inner, None);
        }
        !ended
    }
}

/// Keeps one fault per light and effect: a light that fails on each frame
/// shows once, with its last error. Answers `true` when `faults` changed.
fn merge(faults: &mut Vec<Fault>, new: Vec<Fault>) -> bool {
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

#[derive(Debug, Clone, Copy, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutputChange {
    lights: Option<bool>,
    audio: Option<bool>,
}

fn describe(inner: &Inner) -> Value {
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
