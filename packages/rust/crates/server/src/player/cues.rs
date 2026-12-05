//! The session that plays a `cues` scene: the clock of the audio leads, and
//! each light takes the native commands of its cues. No stream opens.

use std::collections::BTreeSet;
use std::time::Instant;

use super::audio::Clock;
use super::commands::Commands;
use super::engine::{Fault, Frame, Load, Output, Session};
use super::stage::LEAD_IN;
use crate::change::Set;
use crate::stage::{Mode, Scene, due, paint, state_at};

/// A light of the room, as the preview paints it.
#[derive(Debug)]
struct Light {
    device: String,
    pixels: usize,
    segments: Option<usize>,
}

#[derive(Debug)]
pub(crate) struct Cueing {
    scene: Scene,
    /// The placed lights, in the order of the pixels of the room.
    lights: Vec<Light>,
    /// Every light of the room, placed or not: each takes its cues.
    devices: Vec<String>,
    clock: Box<dyn Clock>,
    commands: Box<dyn Commands>,
    open: bool,
    /// The end of the lead-in. The clock starts then.
    lead_in: Option<Instant>,
    /// The music time up to which the cues went out.
    sent: f64,
    /// The lights whose last look was a scene of the device or a drawing.
    stored: BTreeSet<String>,
    pending: Vec<Fault>,
}

impl Cueing {
    pub(crate) fn new(load: Load, clock: Box<dyn Clock>, commands: Box<dyn Commands>) -> Self {
        let lights = load
            .room
            .lights
            .iter()
            .map(|light| Light {
                segments: load
                    .plans
                    .iter()
                    .find(|plan| plan.device.as_str() == light.device)
                    .and_then(|plan| plan.segments),
                device: light.device.clone(),
                pixels: light.pixels.len(),
            })
            .collect();
        Self {
            scene: load.scene,
            lights,
            devices: load.devices.iter().map(ToString::to_string).collect(),
            clock,
            commands,
            open: false,
            lead_in: None,
            sent: 0.0,
            stored: BTreeSet::new(),
            pending: Vec::new(),
        }
    }

    /// A positive `offset_ms` moves the lights later.
    fn music_time(&self, t: f64) -> f64 {
        t - self.scene.offset_ms / 1000.0
    }

    fn send(&mut self, device: &str, set: Set) {
        if set.looks() > 0 {
            if set.stored() {
                self.stored.insert(device.to_owned());
            } else {
                self.stored.remove(device);
            }
        }
        self.commands.send(device, set);
    }

    /// The values that `device` takes at `at` with `scene`: the state at
    /// `at` plus its lead, since the cues of the lead went out already.
    fn state(scene: &Scene, device: &str, at: f64) -> Set {
        state_at(&scene.cues, device, at + lead(scene, device)).set()
    }

    /// Sends each light its state at `at`, with no replay of the cues
    /// before it.
    fn apply(&mut self, at: f64) {
        let devices = self.devices.clone();
        for device in devices {
            let set = Self::state(&self.scene, &device, at);
            if !set.is_empty() {
                self.send(&device, set);
            }
        }
        self.sent = at;
    }

    /// Sends the cues that the clock passed since the last call.
    fn tick(&mut self, at: f64) {
        if at < self.sent {
            self.sent = at;
            return;
        }
        let devices = self.devices.clone();
        for device in devices {
            let lead = lead(&self.scene, &device);
            let sets: Vec<Set> = due(&self.scene.cues, &device, lead, self.sent, at)
                .into_iter()
                .map(|cue| cue.set.clone())
                .collect();
            for set in sets {
                self.send(&device, set);
            }
        }
        self.sent = at;
    }

    fn open(&mut self) {
        self.commands.open();
        self.open = true;
        self.apply(self.music_time(self.clock.position()));
    }

    fn close(&mut self) {
        let stored: Vec<String> = std::mem::take(&mut self.stored).into_iter().collect();
        self.commands.stop(&stored);
        self.open = false;
    }

    fn start_clock(&mut self) {
        if let Some(error) = self.clock.play() {
            self.pending.push(Fault {
                light: None,
                effect: None,
                error,
            });
        }
    }

    fn preview(&self, at: f64) -> Vec<u8> {
        self.lights
            .iter()
            .flat_map(|light| {
                let state = state_at(&self.scene.cues, &light.device, at);
                paint(&state, light.pixels, light.segments)
            })
            .flatten()
            .collect()
    }
}

impl Session for Cueing {
    fn play(&mut self, output: Output) -> Vec<Fault> {
        self.clock.set_audio(output.audio);
        if output.lights && !self.open {
            self.open();
            self.lead_in = Some(Instant::now() + LEAD_IN);
            return Vec::new();
        }
        if !output.lights && self.open {
            self.close();
        }
        self.start_clock();
        Vec::new()
    }

    fn pause(&mut self) {
        self.lead_in = None;
        self.clock.pause();
    }

    fn stop(&mut self) {
        self.lead_in = None;
        self.clock.pause();
        if self.open {
            self.close();
        }
        self.seek(0.0);
    }

    fn seek(&mut self, t: f64) {
        self.clock.seek(t);
        let at = self.music_time(t);
        if self.open {
            self.apply(at);
        } else {
            self.sent = at;
        }
    }

    fn position(&self) -> f64 {
        self.clock.position()
    }

    fn duration(&self) -> f64 {
        self.clock.duration()
    }

    fn ended(&self) -> bool {
        self.lead_in.is_none() && self.clock.position() >= self.clock.duration() - 1e-3
    }

    /// Sends each light whose state at the time changed with `scene`.
    fn scene(&mut self, scene: Scene) -> Result<(), String> {
        if scene.mode != Mode::Cues {
            return Err("the mode of a scene is fixed at its creation".to_owned());
        }
        let old = std::mem::replace(&mut self.scene, scene);
        if !self.open {
            return Ok(());
        }
        let devices = self.devices.clone();
        for device in devices {
            let set = Self::state(&self.scene, &device, self.sent);
            let before = Self::state(&old, &device, self.sent);
            if set != before && !set.is_empty() {
                self.send(&device, set);
            }
        }
        Ok(())
    }

    fn output(&mut self, output: Output) -> Vec<Fault> {
        self.clock.set_audio(output.audio);
        if output.lights && !self.open {
            self.open();
        } else if !output.lights && self.open {
            self.close();
        }
        Vec::new()
    }

    fn frame(&mut self) -> Frame {
        let t = self.clock.position();
        let at = self.music_time(t);
        match self.lead_in {
            Some(lead) if Instant::now() < lead => {}
            Some(_) => {
                self.lead_in = None;
                self.start_clock();
            }
            None if self.open => self.tick(at),
            None => {}
        }
        Frame {
            t,
            rgb: self.preview(at),
        }
    }

    fn faults(&mut self) -> Vec<Fault> {
        let mut faults = std::mem::take(&mut self.pending);
        faults.extend(self.commands.faults());
        faults
    }
}

/// `lights.<device>.lead`, in seconds.
fn lead(scene: &Scene, device: &str) -> f64 {
    scene
        .lights
        .get(device)
        .and_then(|light| light.lead)
        .unwrap_or(0.0)
}
