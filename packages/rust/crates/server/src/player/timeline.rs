//! The clock and the lead-in that every session shares.

use std::time::Duration;

use tokio::time::Instant;

use super::audio::Clock;
use super::engine::{Fault, Output};
use crate::stage::Scene;

/// Black holds this long after the lights open. An estimate.
pub(super) const LEAD_IN: Duration = Duration::from_millis(1000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Switch {
    Open,
    Close,
    Keep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lead {
    Holds,
    /// The clock started at this frame.
    Ends,
    Off,
}

/// A positive `offset_ms` moves the lights later.
pub(super) fn music_time(scene: &Scene, t: f64) -> f64 {
    t - scene.offset_ms / 1000.0
}

#[derive(Debug)]
pub(super) struct Timeline {
    clock: Box<dyn Clock>,
    /// The end of the lead-in, when the clock starts.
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

    /// Sets the audio of `output`. `open` tells if the lights are open now.
    pub(super) fn switch(&mut self, output: Output, open: bool) -> Switch {
        self.clock.set_audio(output.audio);
        match (output.lights, open) {
            (true, false) => Switch::Open,
            (false, true) => Switch::Close,
            _ => Switch::Keep,
        }
    }

    /// Call it after the session applied `switch` in `play`.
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

    pub(super) fn faults(&mut self) -> Vec<Fault> {
        std::mem::take(&mut self.pending)
    }
}
