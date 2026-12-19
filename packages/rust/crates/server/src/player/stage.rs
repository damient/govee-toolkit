//! The session of a `stream` scene: `stage` renders, the audio clock leads.

use std::fmt;
use std::sync::Arc;

use govee_toolkit::DeviceId;

use super::ahead::Ahead;
use super::audio::Clock;
#[cfg(not(feature = "audio"))]
use super::audio::Silent;
use super::commands::{Commands, LanCommands};
use super::cues::Cueing;
use super::engine::{Audio, Engine, Fault, Frame, Holds, Load, Output, Refusal, Session};
use super::lan::Lan;
use super::lights::{Entry, LightPlan, Lights};
use super::listen::Listening;
use super::timeline::{Lead, Switch, Timeline, music_time};
use crate::devices::Sdk;
use crate::stage::{Engine as Renderer, FaultKind, Mode, Modules, Music, Scene};

/// A seek renders from this many seconds before the new time. The per-pixel
/// low-pass needs them, or a pause after a seek shows a dark room.
const SETTLE: f64 = 1.5;
const SETTLE_STEP: f64 = 1.0 / 30.0;

pub(crate) trait Outputs: Send + Sync + fmt::Debug {
    fn clock(&self, audio: &Audio) -> Result<Box<dyn Clock>, String>;
    fn lights(
        &self,
        plans: Vec<LightPlan>,
        last_beat: Option<f64>,
        entry: Entry,
    ) -> Box<dyn Lights>;
    fn commands(&self, devices: Vec<DeviceId>) -> Box<dyn Commands>;
}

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
        Ok(Box::new(super::audio::Track::new(
            pcm,
            audio.device.clone(),
        )))
    }

    #[cfg(not(feature = "audio"))]
    fn clock(&self, audio: &Audio) -> Result<Box<dyn Clock>, String> {
        Ok(Box::new(Silent::new(audio.duration)))
    }

    fn lights(
        &self,
        plans: Vec<LightPlan>,
        last_beat: Option<f64>,
        entry: Entry,
    ) -> Box<dyn Lights> {
        for plan in &plans {
            self.sdk.fades().stop(&plan.device);
        }
        Box::new(Lan::new(Arc::clone(&self.sdk), plans, last_beat, entry))
    }

    fn commands(&self, devices: Vec<DeviceId>) -> Box<dyn Commands> {
        for device in &devices {
            self.sdk.fades().stop(device);
        }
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
        let entry = Entry {
            blackout: load.blackout,
            transition: load.transition,
            scenes: load.scenes,
        };
        let lights = self
            .outputs
            .lights(load.plans, last_beat(&load.music), entry);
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
            blackout: load.blackout,
            ahead: Ahead::default(),
        }))
    }

    fn listen(&self, audio: Audio) -> Result<Box<dyn Session>, Refusal> {
        let clock = self.outputs.clock(&audio).map_err(Refusal::Invalid)?;
        Ok(Box::new(Listening::new(clock)))
    }
}

#[derive(Debug)]
struct Playing {
    pixels: usize,
    renderer: Renderer,
    music: Arc<Music>,
    timeline: Timeline,
    lights: Box<dyn Lights>,
    lights_open: bool,
    /// The layer faults that the state carries already.
    reported: Vec<(String, FaultKind)>,
    beats: Vec<crate::stage::fx::Event>,
    /// Without it, the lead-in sends the first frame of the scene.
    blackout: bool,
    /// The frames rendered `bulbs.lead` seconds ahead of the clock.
    ahead: Ahead,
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
        // The streams take these frames until the clock reaches the first
        // frame rendered ahead.
        self.ahead.clear();
        let lead = self.renderer.scene().bulbs().lead;
        while x < at + lead - SETTLE_STEP / 2.0 {
            self.ahead.push(self.renderer.render(x));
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

    fn modules(&mut self, modules: &Modules) -> bool {
        self.renderer.replace_modules(modules);
        true
    }

    fn output(&mut self, output: Output) {
        let switch = self.timeline.switch(output, self.lights_open);
        self.switch(switch);
    }

    fn frame(&mut self) -> Frame {
        let t = self.timeline.position();
        if self.timeline.lead() == Lead::Holds && self.blackout {
            return Frame {
                t,
                rgb: vec![0; 3 * self.pixels],
            };
        }
        let at = music_time(self.renderer.scene(), t);
        let lead = self.renderer.scene().bulbs().lead;
        self.music.events("beat", at, at + lead, &mut self.beats);
        let beat = self.beats.first().map(|beat| beat.index);
        self.ahead.push(self.renderer.render(at + lead));
        let Some((now, ahead)) = self.ahead.at(at) else {
            return Frame {
                t,
                rgb: vec![0; 3 * self.pixels],
            };
        };
        if self.lights_open {
            self.lights.frame(at, now, ahead, beat);
        }
        Frame {
            t,
            rgb: now.rgb().to_vec(),
        }
    }

    fn hold(&mut self, holds: &Holds, level: u8) -> Option<tokio::task::JoinHandle<()>> {
        let closing = self.lights.hold(holds, level);
        if closing.is_empty() {
            return None;
        }
        Some(tokio::spawn(async move {
            futures_util::future::join_all(closing).await;
        }))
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
