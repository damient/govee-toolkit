//! The session that plays a `cues` scene: the clock of the audio leads, and
//! each light takes the native commands of its cues. No stream opens.

use std::collections::BTreeSet;

use super::audio::Clock;
use super::commands::Commands;
use super::engine::{Fault, Frame, Load, Output, Session};
use super::timeline::{Lead, Switch, Timeline, music_time};
use crate::change::Set;
use crate::stage::{Cues, Mode, Scene, paint};

/// A light of the room, as the preview paints it.
#[derive(Debug)]
struct Light {
    device: String,
    pixels: usize,
    segments: Option<usize>,
}

/// The commands to the lights, and what they keep from the commands.
#[derive(Debug)]
struct Out {
    commands: Box<dyn Commands>,
    /// The lights whose last look was a scene of the device or a drawing.
    stored: BTreeSet<String>,
}

impl Out {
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
}

#[derive(Debug)]
pub(crate) struct Cueing {
    scene: Scene,
    cues: Cues,
    /// The placed lights, in the order of the pixels of the room.
    lights: Vec<Light>,
    /// Every light of the room, placed or not: each takes its cues.
    devices: Vec<String>,
    timeline: Timeline,
    out: Out,
    open: bool,
    /// The music time up to which the cues went out.
    sent: f64,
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
            cues: Cues::new(&load.scene.cues),
            scene: load.scene,
            lights,
            devices: load.devices.iter().map(ToString::to_string).collect(),
            timeline: Timeline::new(clock),
            out: Out {
                commands,
                stored: BTreeSet::new(),
            },
            open: false,
            sent: 0.0,
        }
    }

    /// The values that `device` takes at `at` with `scene`: the state at
    /// `at` plus its lead, since the cues of the lead went out already.
    fn state(scene: &Scene, cues: &Cues, device: &str, at: f64) -> Set {
        cues.state_at(device, at + lead(scene, device)).set()
    }

    /// Sends each light its state at `at`, with no replay of the cues
    /// before it.
    fn apply(&mut self, at: f64) {
        for device in &self.devices {
            let set = Self::state(&self.scene, &self.cues, device, at);
            if !set.is_empty() {
                self.out.send(device, set);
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
        for device in &self.devices {
            let lead = lead(&self.scene, device);
            for cue in self.cues.due(device, lead, self.sent, at) {
                self.out.send(device, cue.set.clone());
            }
        }
        self.sent = at;
    }

    fn switch(&mut self, switch: Switch) {
        match switch {
            Switch::Open => {
                self.out.commands.open();
                self.open = true;
                self.apply(music_time(&self.scene, self.timeline.position()));
            }
            Switch::Close => {
                let stored: Vec<String> =
                    std::mem::take(&mut self.out.stored).into_iter().collect();
                self.out.commands.stop(&stored);
                self.open = false;
            }
            Switch::Keep => {}
        }
    }

    fn preview(&self, at: f64) -> Vec<u8> {
        self.lights
            .iter()
            .flat_map(|light| {
                let state = self.cues.state_at(&light.device, at);
                paint(&state, light.pixels, light.segments)
            })
            .flatten()
            .collect()
    }
}

impl Session for Cueing {
    fn play(&mut self, output: Output) {
        let switch = self.timeline.switch(output, self.open);
        self.switch(switch);
        self.timeline.start(switch);
    }

    fn pause(&mut self) {
        self.timeline.pause();
    }

    fn stop(&mut self) {
        self.timeline.pause();
        if self.open {
            self.switch(Switch::Close);
        }
        self.seek(0.0);
    }

    fn seek(&mut self, t: f64) {
        self.timeline.seek(t);
        let at = music_time(&self.scene, t);
        if self.open {
            self.apply(at);
        } else {
            self.sent = at;
        }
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

    /// Sends each light whose state at the time changed with `scene`.
    fn scene(&mut self, scene: Scene) -> Result<(), String> {
        if scene.mode != Mode::Cues {
            return Err("the mode of a scene is fixed at its creation".to_owned());
        }
        let old = std::mem::replace(&mut self.scene, scene);
        let old_cues = std::mem::replace(&mut self.cues, Cues::new(&self.scene.cues));
        if !self.open {
            return Ok(());
        }
        for device in &self.devices {
            let set = Self::state(&self.scene, &self.cues, device, self.sent);
            let before = Self::state(&old, &old_cues, device, self.sent);
            if set != before && !set.is_empty() {
                self.out.send(device, set);
            }
        }
        Ok(())
    }

    fn output(&mut self, output: Output) {
        let switch = self.timeline.switch(output, self.open);
        self.switch(switch);
    }

    fn frame(&mut self) -> Frame {
        let t = self.timeline.position();
        let at = music_time(&self.scene, t);
        if self.timeline.lead() == Lead::Off && self.open {
            self.tick(at);
        }
        Frame {
            t,
            rgb: self.preview(at),
        }
    }

    fn faults(&mut self) -> Vec<Fault> {
        let mut faults = self.timeline.faults();
        faults.extend(self.out.commands.faults());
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
