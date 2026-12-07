//! The session that plays a scene: the `stage` module renders,
//! the clock of the audio leads, and the lights follow.

use std::fmt;
use std::sync::Arc;

use govee_toolkit::DeviceId;

use super::audio::Clock;
#[cfg(not(feature = "audio"))]
use super::audio::Silent;
use super::commands::{Commands, LanCommands};
use super::cues::Cueing;
use super::engine::{Audio, Engine, Fault, Frame, Load, Output, Refusal, Session};
use super::lan::Lan;
use super::lights::{LightPlan, Lights};
use super::listen::Listening;
use super::timeline::{Lead, Switch, Timeline, music_time};
use crate::devices::Sdk;
use crate::stage::{Engine as Renderer, FaultKind, Mode, Music, Scene};

/// A seek renders this many seconds before the new time, at `SETTLE_STEP`,
/// so that the per-pixel low-pass reaches the colors of the scene. Without
/// it, the frame held in a pause after a seek shows a dark room.
const SETTLE: f64 = 1.5;
const SETTLE_STEP: f64 = 1.0 / 30.0;

/// Where the clock and the lights come from. Tests give fakes.
pub(crate) trait Outputs: Send + Sync + fmt::Debug {
    fn clock(&self, audio: &Audio) -> Result<Box<dyn Clock>, String>;
    /// `last_beat` is the time of the last beat of the music, in seconds.
    fn lights(&self, plans: Vec<LightPlan>, last_beat: Option<f64>) -> Box<dyn Lights>;
    /// The native commands of a `cues` scene to `devices`.
    fn commands(&self, devices: Vec<DeviceId>) -> Box<dyn Commands>;
}

/// The audio output of this computer and the lights over `lan`.
#[derive(Debug)]
pub(crate) struct Hardware {
    pub(crate) sdk: Arc<Sdk>,
}

impl Outputs for Hardware {
    #[cfg(feature = "audio")]
    fn clock(&self, audio: &Audio) -> Result<Box<dyn Clock>, String> {
        let Some(path) = &audio.path else {
            return Ok(Box::new(super::audio::Silent::new(audio.duration)));
        };
        let pcm = super::decode::decode(path)?;
        Ok(Box::new(super::audio::Track::new(pcm)))
    }

    #[cfg(not(feature = "audio"))]
    fn clock(&self, audio: &Audio) -> Result<Box<dyn Clock>, String> {
        Ok(Box::new(Silent::new(audio.duration)))
    }

    fn lights(&self, plans: Vec<LightPlan>, last_beat: Option<f64>) -> Box<dyn Lights> {
        Box::new(Lan::new(Arc::clone(&self.sdk), plans, last_beat))
    }

    fn commands(&self, devices: Vec<DeviceId>) -> Box<dyn Commands> {
        Box::new(LanCommands::new(Arc::clone(&self.sdk), devices))
    }
}

#[derive(Debug)]
pub(crate) struct Stage {
    pub(crate) outputs: Arc<dyn Outputs>,
}

fn last_beat(music: &Music) -> Option<f64> {
    let mut beats = Vec::new();
    music.events("beat", f64::NEG_INFINITY, f64::INFINITY, &mut beats);
    beats.last().map(|beat| beat.t)
}

impl Engine for Stage {
    fn load(&self, load: Load) -> Result<Box<dyn Session>, Refusal> {
        let clock = self.outputs.clock(&load.audio).map_err(Refusal::Invalid)?;
        if load.scene.mode == Mode::Cues {
            let commands = self.outputs.commands(load.devices.clone());
            return Ok(Box::new(Cueing::new(load, clock, commands)));
        }
        let lights = self.outputs.lights(load.plans, last_beat(&load.music));
        let renderer = Renderer::new(
            load.scene,
            &load.room,
            Arc::clone(&load.music),
            &load.modules,
        );
        Ok(Box::new(Playing {
            pixels: load.room.len(),
            renderer,
            music: load.music,
            timeline: Timeline::new(clock),
            lights,
            lights_open: false,
            reported: Vec::new(),
            beats: Vec::new(),
        }))
    }

    fn listen(&self, audio: Audio) -> Result<Box<dyn Session>, Refusal> {
        let clock = self.outputs.clock(&audio).map_err(Refusal::Invalid)?;
        Ok(Box::new(Listening::new(clock)))
    }
}

#[derive(Debug)]
struct Playing {
    /// The pixels of the room.
    pixels: usize,
    renderer: Renderer,
    music: Arc<Music>,
    timeline: Timeline,
    lights: Box<dyn Lights>,
    lights_open: bool,
    /// The layer faults that the state carries already.
    reported: Vec<(String, FaultKind)>,
    beats: Vec<crate::stage::fx::Event>,
}

impl Playing {
    fn switch(&mut self, switch: Switch) {
        match switch {
            Switch::Open => {
                self.lights.open();
                self.lights_open = true;
            }
            Switch::Close => {
                self.lights.stop();
                self.lights_open = false;
            }
            Switch::Keep => {}
        }
    }
}

impl Session for Playing {
    /// `output` changes nothing while paused: the switch applies here.
    fn play(&mut self, output: Output) {
        let switch = self.timeline.switch(output, self.lights_open);
        self.switch(switch);
        self.timeline.start(switch);
    }

    fn pause(&mut self) {
        self.timeline.pause();
    }

    fn stop(&mut self) {
        self.timeline.pause();
        if self.lights_open {
            self.switch(Switch::Close);
        }
        // After the lights close: the frame at 0 goes to the preview alone.
        self.seek(0.0);
    }

    fn seek(&mut self, t: f64) {
        self.timeline.seek(t);
        let at = music_time(self.renderer.scene(), t);
        let mut x = (at - SETTLE).max(0.0);
        self.renderer.seek(x);
        while x < at - SETTLE_STEP / 2.0 {
            self.renderer.render(x);
            x += SETTLE_STEP;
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

    fn scene(&mut self, scene: Scene) -> Result<(), String> {
        if scene.mode != Mode::Stream {
            return Err("the mode of a scene is fixed at its creation".to_owned());
        }
        self.renderer.replace_scene(scene);
        Ok(())
    }

    fn output(&mut self, output: Output) {
        let switch = self.timeline.switch(output, self.lights_open);
        self.switch(switch);
    }

    fn frame(&mut self) -> Frame {
        let t = self.timeline.position();
        if self.timeline.lead() == Lead::Holds {
            return Frame {
                t,
                rgb: vec![0; 3 * self.pixels],
            };
        }
        let at = music_time(self.renderer.scene(), t);
        let lead = self.renderer.scene().bulbs().lead;
        self.music.events("beat", at, at + lead, &mut self.beats);
        let beat = self.beats.first().map(|beat| beat.index);
        let output = self.renderer.render(at);
        if self.lights_open {
            self.lights.frame(at, output, beat);
        }
        Frame {
            t,
            rgb: output.rgb().to_vec(),
        }
    }

    fn faults(&mut self) -> Vec<Fault> {
        let mut faults = self.timeline.faults();
        faults.extend(self.lights.faults());
        for fault in self.renderer.faulted() {
            let known =
                |(layer, kind): &(String, FaultKind)| *layer == fault.layer && *kind == fault.kind;
            if self.reported.iter().any(known) {
                continue;
            }
            self.reported.push((fault.layer.clone(), fault.kind));
            faults.push(Fault {
                light: None,
                effect: Some(fault.effect.clone()),
                error: fault.message.clone(),
            });
        }
        faults
    }
}
