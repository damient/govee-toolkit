//! Renders a scene over the pixels of a room: `docs/stage.md`, "Render".

pub(crate) mod math;

mod beams;
mod derived;
mod layer;

use std::sync::Arc;

use derived::Derived;
use layer::LayerRt;
use math::{blend, ducked, envelope};
use serde::Serialize;

use crate::stage::fx::FrameState;
use crate::stage::host::{FxError, Modules};
use crate::stage::music::Music;
use crate::stage::room::RoomPixels;
use crate::stage::scene::Scene;

const FIRST_DT: f64 = 1.0 / 60.0;

/// Why a layer renders nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fault {
    /// The layer id.
    pub layer: String,
    /// `effect` of the layer.
    pub effect: String,
    /// The kind of fault.
    pub kind: FaultKind,
    /// The text of the effect for [`FaultKind::Create`].
    pub message: String,
}

/// The kind of a [`Fault`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultKind {
    /// No imported module holds the effect.
    MissingEffect,
    /// A parameter fails the manifest.
    Params,
    /// The effect refused its creation.
    Create,
    /// The script raised an error.
    Error,
    /// The effect ran out of time.
    Budget,
}

/// RGB, 3 bytes per pixel, in room order.
#[derive(Debug, Clone, Default)]
pub struct Output {
    /// The time of the frame, in seconds of the music.
    pub t: f64,
    rgb: Vec<u8>,
    /// The layout of a room does not change during a session: a copy of a
    /// frame shares it.
    lights: Arc<[(String, usize, usize)]>,
}

impl Output {
    /// Copies `other` into the buffers of `self`, with no allocation when
    /// the sizes match.
    pub(crate) fn copy_from(&mut self, other: &Self) {
        self.t = other.t;
        self.rgb.clone_from(&other.rgb);
        self.lights = Arc::clone(&other.lights);
    }

    /// Every pixel of the room: the body of a preview frame.
    #[must_use]
    pub fn rgb(&self) -> &[u8] {
        &self.rgb
    }

    /// Each light and its bytes, in room order.
    pub fn lights(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.lights
            .iter()
            .map(|(d, a, b)| (d.as_str(), self.rgb.get(*a..*b).unwrap_or_default()))
    }

    /// The bytes of one light.
    #[must_use]
    pub fn light(&self, device: &str) -> Option<&[u8]> {
        self.lights().find(|(d, _)| *d == device).map(|(_, b)| b)
    }

    /// The bytes of the light at `index` in room order.
    #[must_use]
    pub fn light_at(&self, index: usize) -> Option<&[u8]> {
        let (_, a, b) = self.lights.get(index)?;
        self.rgb.get(*a..*b)
    }
}

/// Holds the state of its effects: each stream of frames needs its own engine.
#[derive(Debug)]
pub struct Engine {
    scene: Scene,
    room: RoomPixels,
    music: Arc<Music>,
    modules: Modules,
    d: Derived,
    layers: Vec<LayerRt>,
    /// 3 values per sample of [`Derived::pixels`].
    buf: Vec<f32>,
    sharp: Vec<f32>,
    /// [`Engine::buf`] and [`Engine::sharp`] with one value per pixel of the
    /// room, when a light has a beam.
    flat: (Vec<f32>, Vec<f32>),
    shown: Vec<f32>,
    state: FrameState,
    last: Option<f64>,
    out: Output,
}

impl Engine {
    /// A layer that fails renders nothing, and [`Engine::faults`] says why.
    #[must_use]
    pub fn new(scene: Scene, room: &RoomPixels, music: Arc<Music>, modules: &Modules) -> Self {
        let n = room.len();
        let mut at = 0;
        let mut lights = Vec::with_capacity(room.lights.len());
        for l in &room.lights {
            let len = 3 * l.pixels.len();
            lights.push((l.device.clone(), at, at + len));
            at += len;
        }
        let out = Output {
            t: 0.0,
            rgb: vec![0; 3 * n],
            lights: lights.into(),
        };
        let d = Derived::new(&scene, room, &music);
        let samples = 3 * d.pixels.len();
        let flat = if d.owner.is_empty() { 0 } else { 3 * n };
        let mut engine = Self {
            d,
            scene,
            room: room.clone(),
            music,
            modules: modules.clone(),
            layers: Vec::new(),
            buf: vec![0.0; samples],
            sharp: vec![0.0; samples],
            flat: (vec![0.0; flat], vec![0.0; flat]),
            shown: vec![0.0; 3 * n],
            state: FrameState::default(),
            last: None,
            out,
        };
        engine.layers = engine.prepare();
        for l in &mut engine.layers {
            l.create(&engine.music);
        }
        engine
    }

    fn prepare(&self) -> Vec<LayerRt> {
        let d = &self.d;
        self.scene
            .layers
            .iter()
            .map(|l| LayerRt::prepare(l, &d.pixels, &d.ctx, &self.modules, &self.music))
            .collect()
    }

    /// The scene that renders.
    #[must_use]
    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Why each failed layer renders nothing, in layer order.
    #[must_use]
    pub fn faults(&self) -> Vec<Fault> {
        self.faulted().cloned().collect()
    }

    /// [`Engine::faults`] without a copy.
    pub fn faulted(&self) -> impl Iterator<Item = &Fault> {
        self.layers.iter().filter_map(|l| l.fault.as_ref())
    }

    /// Keeps the time, the low-pass and each effect whose creation request
    /// does not change.
    pub fn replace_scene(&mut self, scene: Scene) {
        self.scene = scene;
        self.d = Derived::new(&self.scene, &self.room, &self.music);
        let mut old = std::mem::take(&mut self.layers);
        let mut layers = self.prepare();
        for l in &mut layers {
            let same_id = old.iter().position(|o| o.layer.id == l.layer.id);
            let reused = same_id
                .and_then(|i| old.get_mut(i))
                .is_some_and(|o| l.adopt(o))
                || old.iter_mut().any(|o| l.adopt(o));
            if !reused {
                l.create(&self.music);
            }
        }
        self.layers = layers;
    }

    /// Keeps each effect whose module is the same `Arc`.
    pub fn replace_modules(&mut self, modules: &Modules) {
        self.modules = modules.clone();
        self.replace_scene(self.scene.clone());
    }

    /// A move backward creates the effects again, except an effect that an
    /// error or its budget stopped.
    pub fn seek(&mut self, t: f64) {
        if self.last.is_some_and(|last| t < last) {
            self.rewind();
        }
        self.last = None;
    }

    fn rewind(&mut self) {
        for l in &mut self.layers {
            l.env = 0.0;
            l.duck_env = 0.0;
            let stopped = l
                .fault
                .as_ref()
                .is_some_and(|f| matches!(f.kind, FaultKind::Error | FaultKind::Budget));
            if !stopped {
                l.create(&self.music);
            }
        }
    }

    /// The caller applies `offset_ms`. A time before the last one is a seek.
    #[allow(clippy::cast_possible_truncation, clippy::many_single_char_names)]
    pub fn render(&mut self, t: f64) -> &Output {
        if self.last.is_some_and(|last| t < last - 1e-3) {
            self.seek(t);
        }
        let dt = self
            .last
            .map_or(FIRST_DT, |last| (t - last).clamp(0.001, 0.25));
        self.last = Some(t);
        self.state.t = t;
        self.state.dt = dt;
        self.music.fill(t, &mut self.state);
        self.buf.fill(0.0);
        self.sharp.fill(0.0);
        for l in &mut self.layers {
            let o0 = envelope(l.layer.from, l.layer.to, l.layer.fade, l.layer.opacity, t);
            if o0 <= 0.0 {
                l.env = 0.0;
                continue;
            }
            let mut o = o0 as f32;
            if let Some(m) = l.layer.modulate {
                let x = self.state.bands.get(m.by);
                let rate = if x > l.env { m.attack } else { m.release };
                l.env += (x - l.env) * (dt * rate).min(1.0) as f32;
                o *= (m.floor + m.gain * f64::from(l.env)) as f32;
            }
            if let Some(d) = &l.layer.duck {
                let on = ducked(&l.duck, t);
                l.duck_env += (f32::from(u8::from(on)) - l.duck_env) * (dt * 6.0).min(1.0) as f32;
                o *= (1.0 - d.depth * f64::from(l.duck_env)) as f32;
            }
            let Some(fx) = &mut l.fx else { continue };
            l.palette
                .as_ref()
                .unwrap_or(&self.d.palette)
                .state(t, &mut self.state.palette);
            match fx.frame(&self.state, &mut l.out) {
                Ok(alpha) => {
                    l.overruns <<= 1;
                    o *= alpha;
                }
                Err(FxError::Budget) if l.skip_overrun() => continue,
                Err(e) => {
                    l.stop(&e);
                    continue;
                }
            }
            if o.is_nan() || o <= 0.0 {
                continue;
            }
            let dst = if l.layer.sharp {
                &mut self.sharp
            } else {
                &mut self.buf
            };
            for (i, c) in l.hit.iter().zip(l.out.as_chunks::<4>().0) {
                let [r, g, b, w] = *c;
                if w <= 0.0 {
                    continue;
                }
                if let Some(px) = dst.get_mut(3 * i..3 * i + 3) {
                    for (a, c) in px.iter_mut().zip([r, g, b]) {
                        *a = blend(l.layer.blend, *a, c, o);
                    }
                }
            }
        }
        self.finish(dt, t)
    }

    fn finish(&mut self, dt: f64, t: f64) -> &Output {
        let gamma = self.d.master.gamma;
        let (buf, sharp) = if self.d.owner.is_empty() {
            (&self.buf, &self.sharp)
        } else {
            beams::reduce(&self.d.owner, &self.buf, &mut self.flat.0);
            beams::reduce(&self.d.owner, &self.sharp, &mut self.flat.1);
            (&self.flat.0, &self.flat.1)
        };
        for (tone, &(_, a, b)) in self.d.tones.iter().zip(self.out.lights.iter()) {
            if let (Some(target), Some(spark), Some(shown), Some(bytes)) = (
                buf.get(a..b),
                sharp.get(a..b),
                self.shown.get_mut(a..b),
                self.out.rgb.get_mut(a..b),
            ) {
                tone.settle(dt, gamma, target, spark, shown, bytes);
            }
        }
        self.out.t = t;
        &self.out
    }
}
