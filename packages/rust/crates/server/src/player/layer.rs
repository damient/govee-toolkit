//! A track that plays alone under a scene with no track: the scene drives
//! the lights, the track drives the speaker. `load` with `mix` puts the two
//! together.

use std::sync::Arc;

use serde_json::Value;

use super::engine::{Fault, Output, Session};
use super::{FRAME, Inner, KEEP, Loaded, Player, Refused, Status, merge};

#[derive(Debug)]
pub(super) struct Under {
    session: Box<dyn Session>,
    pub(super) track: String,
    repeat: bool,
    playing: bool,
}

/// A scene with no track.
fn silent(loaded: Option<&Loaded>) -> bool {
    loaded.is_some_and(|l| l.track.is_none() && l.scene.is_some())
}

/// A track alone.
fn alone(loaded: Option<&Loaded>) -> bool {
    loaded.is_some_and(|l| l.scene.is_none() && l.track.is_some())
}

impl Inner {
    pub(super) fn play_under(&mut self) -> Vec<Fault> {
        let output = self.output;
        match self.under.as_mut() {
            Some(under) if !under.playing => {
                under.playing = true;
                under.session.play(output);
                under.session.faults()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn pause_under(&mut self) {
        if let Some(under) = self.under.as_mut().filter(|u| u.playing) {
            under.session.pause();
            under.playing = false;
        }
    }

    pub(super) fn drop_under(&mut self) {
        if let Some(mut under) = self.under.take() {
            under.session.stop();
        }
    }

    pub(super) fn output_under(&mut self, output: Output) -> Vec<Fault> {
        match self.under.as_mut() {
            Some(under) if under.playing => {
                under.session.output(output);
                under.session.faults()
            }
            _ => Vec::new(),
        }
    }

    /// The end of the track under the scene: it starts again, or it goes.
    pub(super) fn tick_under(&mut self) -> Vec<Fault> {
        let output = self.output;
        let Some(under) = self.under.as_mut().filter(|u| u.playing) else {
            return Vec::new();
        };
        let mut faults = under.session.faults();
        if under.session.ended() {
            under.session.stop();
            if under.repeat {
                under.session.play(output);
                faults.extend(under.session.faults());
            } else {
                self.under = None;
            }
        }
        faults
    }

    /// The track under the scene becomes what the player holds. The scene
    /// stops. Answers `false` when no track is under the scene.
    pub(super) fn promote(&mut self) -> bool {
        let Some(under) = self.under.take() else {
            return false;
        };
        if let Some(scene) = self.session.as_mut() {
            scene.stop();
        }
        self.status = if under.playing {
            Status::Playing
        } else {
            Status::Paused
        };
        self.loaded = Some(Loaded {
            track: Some(under.track),
            scene: None,
            room: None,
            repeat: under.repeat,
        });
        self.session = Some(under.session);
        true
    }
}

impl Player {
    /// `load` with `mix`. A scene with no track goes over a track alone, and
    /// a track alone goes under a scene with no track. Any other pair
    /// replaces what is loaded, as `load` does.
    pub(crate) fn layer(
        self: &Arc<Self>,
        session: Box<dyn Session>,
        loaded: Loaded,
        client: Option<&str>,
    ) -> Value {
        let mut inner = self.inner();
        let held = inner.loaded.clone();
        let held = held.as_ref();
        if alone(Some(&loaded)) && silent(held) {
            return self.slide_under(inner, session, loaded, client);
        }
        let started = matches!(inner.status, Status::Playing | Status::Paused);
        if !silent(Some(&loaded))
            || !(alone(held) && started || silent(held) && inner.under.is_some())
        {
            drop(inner);
            return self.load(session, loaded, client);
        }
        inner.halt();
        let old = inner.session.take();
        if alone(held) {
            let track = held.and_then(|l| l.track.clone()).unwrap_or_default();
            let repeat = held.is_some_and(|l| l.repeat);
            if let Some(session) = old {
                inner.under = Some(Under {
                    session,
                    track,
                    repeat,
                    playing: inner.status == Status::Playing,
                });
            }
        } else if let Some(mut scene) = old {
            scene.stop();
        }
        inner.session = Some(session);
        inner.loaded = Some(loaded);
        inner.status = Status::Stopped;
        inner.faults.clear();
        self.publish(&inner, client)
    }

    /// Puts the track `session` under the scene that the player holds. It
    /// plays at once when the scene plays.
    fn slide_under(
        &self,
        mut inner: std::sync::MutexGuard<'_, Inner>,
        session: Box<dyn Session>,
        loaded: Loaded,
        client: Option<&str>,
    ) -> Value {
        inner.drop_under();
        inner.under = Some(Under {
            session,
            track: loaded.track.unwrap_or_default(),
            repeat: loaded.repeat,
            playing: false,
        });
        if inner.status == Status::Playing {
            let faults = inner.play_under();
            merge(&mut inner.faults, faults);
        }
        self.publish(&inner, client)
    }

    /// Stops the scene and keeps the track under it, as it was. With no
    /// track under the scene, the same as `stop`.
    pub(crate) fn lift(self: &Arc<Self>, client: Option<&str>) -> Result<Value, Refused> {
        let mut inner = self.inner();
        if inner.under.is_none() {
            drop(inner);
            return self.stop(client);
        }
        inner.halt();
        inner.promote();
        inner.ticker = Some(if inner.status == Status::Playing {
            self.ticker(FRAME, Self::tick)
        } else {
            self.ticker(KEEP, Self::keep)
        });
        Ok(self.publish(&inner, client))
    }
}
