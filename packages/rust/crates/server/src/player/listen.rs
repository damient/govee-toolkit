//! The session that plays the audio of a track alone: no scene, no pixel,
//! no light.

use super::audio::Clock;
use super::engine::{Fault, Frame, Output, Session};
use crate::stage::Scene;

#[derive(Debug)]
pub(crate) struct Listening {
    clock: Box<dyn Clock>,
    pending: Vec<Fault>,
}

impl Listening {
    pub(crate) fn new(clock: Box<dyn Clock>) -> Self {
        Self {
            clock,
            pending: Vec::new(),
        }
    }
}

impl Session for Listening {
    /// `output.lights` has no effect: the session has no light.
    fn play(&mut self, output: Output) -> Vec<Fault> {
        self.clock.set_audio(output.audio);
        if let Some(error) = self.clock.play() {
            self.pending.push(Fault {
                light: None,
                effect: None,
                error,
            });
        }
        Vec::new()
    }

    fn pause(&mut self) {
        self.clock.pause();
    }

    fn stop(&mut self) {
        self.clock.pause();
        self.clock.seek(0.0);
    }

    fn seek(&mut self, t: f64) {
        self.clock.seek(t);
    }

    fn position(&self) -> f64 {
        self.clock.position()
    }

    fn duration(&self) -> f64 {
        self.clock.duration()
    }

    fn ended(&self) -> bool {
        self.clock.position() >= self.clock.duration() - 1e-3
    }

    fn scene(&mut self, _: Scene) -> Result<(), String> {
        Err("the track plays alone: load a scene first".to_owned())
    }

    fn output(&mut self, output: Output) -> Vec<Fault> {
        self.clock.set_audio(output.audio);
        Vec::new()
    }

    fn frame(&mut self) -> Frame {
        Frame {
            t: self.clock.position(),
            rgb: Vec::new(),
        }
    }

    fn faults(&mut self) -> Vec<Fault> {
        std::mem::take(&mut self.pending)
    }
}
