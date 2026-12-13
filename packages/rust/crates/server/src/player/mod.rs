//! `/api/player`: one player per server, and its state machine.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::ws::Utf8Bytes;
use serde::Serialize;
use serde_json::Value;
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
mod deliver;
mod edit;
#[cfg(test)]
mod edit_tests;
pub(crate) mod engine;
mod hold;
mod lan;
mod layer;
#[cfg(test)]
mod layer_tests;
mod lights;
pub(crate) use deliver::stream_restore_verbs;
pub(crate) use lights::{mean_runs, zone_run};
mod listen;
mod outro;
pub(crate) mod palettes;
mod players;
mod routes;
#[cfg(test)]
mod session_tests;
#[cfg(feature = "audio")]
mod speaker;
mod stage;
mod start;
mod state;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod timed_tests;
mod timeline;
mod ws;

pub(crate) use engine::{Engine, FULL, Hold, Holds, scaled};
use engine::{Fault, Output, Session};
pub(crate) use players::Players;
pub(crate) use routes::{Sources, routes};
#[cfg(feature = "audio")]
pub(crate) use speaker::outputs;
pub(crate) use stage::{Hardware, Stage};
use state::{describe, merge};

/// Seconds. Fails when the file does not decode or the build has no audio.
pub(crate) fn audio_duration(path: &std::path::Path) -> Result<f64, String> {
    #[cfg(feature = "audio")]
    return decode::duration(path);
    #[cfg(not(feature = "audio"))]
    {
        let _ = path;
        Err("this build reads no audio: import the track with its `music.json`".to_owned())
    }
}

const FRAME: Duration = Duration::from_micros(33_334);

/// A pause sends the held frame at this interval to keep each stream armed.
/// A stream disarms after about 60 s with no frame (seen, not measured).
const KEEP: Duration = Duration::from_secs(20);

/// A preview reader that falls this many frames behind skips them.
const FRAMES: usize = 8;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Status {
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
    /// While a program of Autopilot runs: the lights that users hold, and
    /// the room level.
    holds: Option<(engine::Holds, u8)>,
    /// The claims that the holds of Autopilot do not carry yet.
    claims: engine::Holds,
    /// The id of the audio output, or `None` for the default output.
    device: Option<String>,
}

impl Inner {
    fn halt(&mut self) {
        if let Some(ticker) = self.ticker.take() {
            ticker.abort();
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refused {
    NotLoaded,
    Invalid(String),
}

#[derive(Debug)]
pub(crate) struct Player {
    inner: Mutex<Inner>,
    states: broadcast::Sender<Utf8Bytes>,
    frames: broadcast::Sender<Bytes>,
    events: Events,
}

impl Player {
    /// The player of the audio output `device`. `None` is the default output.
    pub(crate) fn on(events: Events, device: Option<String>) -> Self {
        Self {
            inner: Mutex::new(Inner {
                device,
                ..Inner::default()
            }),
            states: broadcast::channel(FRAMES).0,
            frames: broadcast::channel(FRAMES).0,
            events,
        }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The id of the audio output of the player. `None`: the default output.
    pub(crate) fn device(&self) -> Option<String> {
        self.inner().device.clone()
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
        if let Some((holds, level)) = inner.holds.clone()
            && let Some(session) = inner.session.as_mut()
        {
            session.hold(&holds, level);
        }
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
            session.play(output);
            let mut faults = session.faults();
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

    /// Sends the frame at 0 to the preview, which holds the last frame.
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

    /// Stops and unloads the scene of `room`. Answers `false`, and changes
    /// nothing, when the player holds no scene of `room`.
    pub(crate) fn eject(&self, room: &str) -> bool {
        let mut inner = self.inner();
        if inner.loaded.as_ref().and_then(|l| l.room.as_deref()) != Some(room) {
            return false;
        }
        inner.halt();
        if let Some(mut session) = inner.session.take() {
            session.stop();
        }
        inner.drop_under();
        inner.loaded = None;
        inner.status = Status::Empty;
        inner.faults.clear();
        self.publish(&inner, None);
        true
    }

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
            session.output(output);
            let mut faults = session.faults();
            faults.extend(inner.output_under(output));
            merge(&mut inner.faults, faults);
        }
        self.publish(&inner, client)
    }

    fn ticker(self: &Arc<Self>, period: Duration, step: fn(&Self) -> bool) -> JoinHandle<()> {
        let player: Weak<Self> = Arc::downgrade(self);
        tokio::spawn(async move {
            // The first tick waits: the lights already hold the last frame.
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

    /// Sends the held frame again. Answers `false` out of a pause.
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

    /// Answers `false` when the playback ended.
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
        self.send(&frame);
        if !ended {
            if merge(&mut inner.faults, faults) {
                self.publish(&inner, None);
            }
            return true;
        }
        if inner.promote() {
            merge(&mut inner.faults, faults);
            self.publish(&inner, None);
            return true;
        }
        let repeat = inner.loaded.as_ref().is_some_and(|l| l.repeat);
        let output = inner.output;
        if let Some(session) = inner.session.as_mut() {
            session.stop();
            if repeat {
                session.play(output);
                faults.extend(session.faults());
            }
        }
        let changed = merge(&mut inner.faults, faults);
        if repeat {
            if changed {
                self.publish(&inner, None);
            }
            return true;
        }
        inner.status = Status::Stopped;
        inner.ticker = None;
        self.publish(&inner, None);
        false
    }
}

#[derive(Debug, Clone, Copy, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutputChange {
    lights: Option<bool>,
    audio: Option<bool>,
}
