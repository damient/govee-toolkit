//! The clock and the lead-in that every session shares: the lights open,
//! black holds for [`LEAD_IN`], then the clock starts.

use std::time::Duration;

use tokio::time::Instant;

use super::audio::Clock;
use super::engine::{Fault, Output};
use crate::stage::Scene;

/// Black holds this long after the lights open, before the audio starts:
/// the streams arm and the lights power on meanwhile. An estimate: tune it
/// on the lights.
pub(super) const LEAD_IN: Duration = Duration::from_millis(1000);

/// What `play` or `output` does with the lights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Switch {
    Open,
    Close,
    Keep,
}

/// The state of the lead-in at a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lead {
    /// Black holds.
    Holds,
    /// The lead-in ended at this frame: the clock started.
    Ends,
    /// No lead-in.
    Off,
}

/// The music time of the frame at the audio position `t`: a positive
/// `offset_ms` moves the lights later.
pub(super) fn music_time(scene: &Scene, t: f64) -> f64 {
    t - scene.offset_ms / 1000.0
}

#[derive(Debug)]
pub(super) struct Timeline {
    clock: Box<dyn Clock>,
    /// The end of the lead-in. The clock starts then.
    lead: Option<Instant>,
    pending: Vec<Fault>,
}

impl Timeline {
    pub(super) fn new(clock: Box<dyn Clock>) -> Self {
        Self {
            clock,
            lead: None,
            pending: Vec::new(),
        }
    }

    pub(super) fn set_audio(&mut self, on: bool) {
        self.clock.set_audio(on);
    }

    /// Sets the audio of `output` and answers the change of the lights.
    /// `open` is `true` when the lights are open.
    pub(super) fn switch(&mut self, output: Output, open: bool) -> Switch {
        self.clock.set_audio(output.audio);
        match (output.lights, open) {
            (true, false) => Switch::Open,
            (false, true) => Switch::Close,
            _ => Switch::Keep,
        }
    }

    /// Call it after the session applied `switch` in `play`: lights that
    /// opened start the lead-in, else the clock starts at once.
    pub(super) fn start(&mut self, switch: Switch) {
        if switch == Switch::Open {
            self.lead = Some(Instant::now() + LEAD_IN);
        } else {
            self.play();
        }
    }

    fn play(&mut self) {
        if let Some(error) = self.clock.play() {
            self.pending.push(Fault {
                light: None,
                effect: None,
                error,
            });
        }
    }

    /// Holds the clock and cancels the lead-in.
    pub(super) fn pause(&mut self) {
        self.lead = None;
        self.clock.pause();
    }

    pub(super) fn seek(&mut self, t: f64) {
        self.clock.seek(t);
    }

    pub(super) fn position(&self) -> f64 {
        self.clock.position()
    }

    pub(super) fn duration(&self) -> f64 {
        self.clock.duration()
    }

    pub(super) fn ended(&self) -> bool {
        self.lead.is_none() && self.clock.position() >= self.clock.duration() - 1e-3
    }

    /// Starts the clock at the end of the lead-in.
    pub(super) fn lead(&mut self) -> Lead {
        match self.lead {
            Some(end) if Instant::now() < end => Lead::Holds,
            Some(_) => {
                self.lead = None;
                self.play();
                Lead::Ends
            }
            None => Lead::Off,
        }
    }

    /// The fault of the audio output since the last call.
    pub(super) fn faults(&mut self) -> Vec<Fault> {
        std::mem::take(&mut self.pending)
    }
}
