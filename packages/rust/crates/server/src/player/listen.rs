//! The session that plays the audio of a track alone: no scene, no pixel,
//! no light.

use super::audio::Clock;
use super::engine::{Fault, Frame, Output, Session};
use super::timeline::{Switch, Timeline};
use crate::stage::Scene;

#[derive(Debug)]
pub(crate) struct Listening {
    timeline: Timeline,
}

impl Listening {
    pub(crate) fn new(clock: Box<dyn Clock>) -> Self {
        Self {
            timeline: Timeline::new(clock),
        }
    }
}

impl Session for Listening {
    /// `output.lights` has no effect: the session has no light.
    fn play(&mut self, output: Output) {
        self.timeline.set_audio(output.audio);
        self.timeline.start(Switch::Keep);
    }

    fn pause(&mut self) {
        self.timeline.pause();
    }

    fn stop(&mut self) {
        self.timeline.pause();
        self.timeline.seek(0.0);
    }

    fn seek(&mut self, t: f64) {
        self.timeline.seek(t);
    }

    fn position(&self) -> f64 {
        self.timeline.position()
    }

    fn duration(&self) -> f64 {
        self.timeline.duration()
    }

    fn ended(&self) -> bool {
        self.timeline.ended()
    }

    fn scene(&mut self, _: Scene) -> Result<(), String> {
        Err("the track plays alone: load a scene first".to_owned())
    }

    fn output(&mut self, output: Output) {
        self.timeline.set_audio(output.audio);
    }

    fn frame(&mut self) -> Frame {
        Frame {
            t: self.timeline.position(),
            rgb: Vec::new(),
        }
    }

    fn faults(&mut self) -> Vec<Fault> {
        self.timeline.faults()
    }
}
