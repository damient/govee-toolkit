//! The engine: renders a scene over the pixels of a room, at any time `t`.
//! `docs/stage.md`, "Render".

pub mod math;

mod layer;

use std::sync::Arc;

use layer::LayerRt;
use math::{Timeline, blend, envelope, step, to_byte};
use serde::Serialize;

use crate::stage::fx::{Context, FrameState, Kind, LightInfo, Pixel};
use crate::stage::host::{FxError, Modules};
use crate::stage::music::Music;
use crate::stage::room::RoomPixels;
use crate::stage::scene::{Master, Scene};

/// The time step of the first frame, and of the first frame after a seek.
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
    /// A sentence for the user. The text of the effect for
    /// [`FaultKind::Create`].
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
    /// The script raised an error. It stays stopped for the rest of the
    /// playback.
    Error,
    /// The effect ran out of time. It stays stopped for the rest of the
    /// playback.
    Budget,
}

/// The bytes of one frame: RGB, 3 bytes per pixel, in room order.
#[derive(Debug, Clone, Default)]
pub struct Output {
    /// The time of the frame, in seconds of the music.
    pub t: f64,
    rgb: Vec<u8>,
    lights: Vec<(String, usize, usize)>,
}

impl Output {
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
}

/// What a scene derives from the room.
#[derive(Debug, Clone)]
struct Derived {
    /// Every pixel of the room, after `zoom`.
    pixels: Vec<Pixel>,
    devices: Vec<String>,
    ctx: Context,
    palette: Timeline,
    master: Master,
    gains: Vec<f32>,
    /// `(attack, release)` per pixel, in seconds.
    tc: Vec<(f64, f64)>,
}

impl Derived {
    #[allow(clippy::cast_possible_truncation)]
    fn new(scene: &Scene, room: &RoomPixels, music: &Music) -> Self {
        let master = scene.master();
        let mut d = Self {
            pixels: Vec::with_capacity(room.len()),
            devices: room.lights.iter().map(|l| l.device.clone()).collect(),
            ctx: Context {
                bounds: room.bounds,
                lights: Vec::new(),
                cycle: scene
                    .cycle
                    .clone()
                    .unwrap_or_else(|| room.lights.iter().map(|l| l.device.clone()).collect()),
                layer: crate::stage::fx::Span::default(),
                music: music.info().clone(),
            },
            palette: Timeline::new(&scene.palettes()),
            master,
            gains: Vec::with_capacity(room.len()),
            tc: Vec::with_capacity(room.len()),
        };
        for l in &room.lights {
            let set = scene.lights.get(&l.device).cloned().unwrap_or_default();
            let mut center = [0.0f64; 3];
            for p in &l.pixels {
                for (c, x) in center.iter_mut().zip(p.pos) {
                    *c += x;
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let n = l.pixels.len().max(1) as f64;
            center = center.map(|c| c / n);
            // A lamp is small against the room: a wave crosses it in one
            // frame and reads as a flash. `zoom` spreads its pixels about
            // its center for the effects.
            let zoom = set
                .zoom
                .unwrap_or(if l.kind == Kind::Lamp { 5.0 } else { 1.0 });
            let gain = (set.gain.unwrap_or(1.0) * master.gain) as f32;
            let tc = (
                set.attack.unwrap_or(master.attack),
                set.release.unwrap_or(master.release),
            );
            for p in &l.pixels {
                let mut q = *p;
                for ((v, c), o) in q.pos.iter_mut().zip(center).zip(p.pos) {
                    *v = c + (o - c) * zoom;
                }
                d.pixels.push(q);
                d.gains.push(gain);
                d.tc.push(tc);
            }
            d.ctx.lights.push(LightInfo {
                id: l.device.clone(),
                kind: l.kind,
                center,
                pixels: u32::try_from(l.pixels.len()).unwrap_or(u32::MAX),
            });
        }
        d
    }
}

/// Renders one scene. The engine holds the state of its effects, so each
/// stream of frames needs its own engine.
#[derive(Debug)]
pub struct Engine {
    scene: Scene,
    room: RoomPixels,
    music: Arc<Music>,
    modules: Modules,
    d: Derived,
    layers: Vec<LayerRt>,
    buf: Vec<f32>,
    sharp: Vec<f32>,
    shown: Vec<f32>,
    state: FrameState,
    last: Option<f64>,
    out: Output,
}

impl Engine {
    /// Creates the engine and the effect of each layer. A layer that fails
    /// renders nothing, and [`Engine::faults`] says why.
    #[must_use]
    pub fn new(scene: Scene, room: &RoomPixels, music: Arc<Music>, modules: &Modules) -> Self {
        let n = room.len();
        let mut out = Output {
            t: 0.0,
            rgb: vec![0; 3 * n],
            lights: Vec::new(),
        };
        let mut at = 0;
        for l in &room.lights {
            let len = 3 * l.pixels.len();
            out.lights.push((l.device.clone(), at, at + len));
            at += len;
        }
        let mut engine = Self {
            d: Derived::new(&scene, room, &music),
            scene,
            room: room.clone(),
            music,
            modules: modules.clone(),
            layers: Vec::new(),
            buf: vec![0.0; 3 * n],
            sharp: vec![0.0; 3 * n],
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
            .map(|l| LayerRt::prepare(l, &d.pixels, &d.devices, &d.ctx, &self.modules, &self.music))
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
        self.layers.iter().filter_map(|l| l.fault.clone()).collect()
    }

    /// Renders a scene from now, and keeps the time, the low-pass and each
    /// effect whose creation request does not change.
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

    /// Moves to `t`. A move backward creates the effects again, except an
    /// effect that trapped or ran out of fuel.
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

    /// Renders the frame at `t`, in seconds of the music. The caller applies
    /// `offset_ms`. A time before the previous one is a seek.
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
                let on = l
                    .duck
                    .iter()
                    .any(|(t0, end)| t >= t0 - 0.1 && t <= end + d.release);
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
        let pixels = self
            .buf
            .as_chunks::<3>()
            .0
            .iter()
            .zip(self.shown.as_chunks_mut::<3>().0);
        let rest = self
            .sharp
            .as_chunks::<3>()
            .0
            .iter()
            .zip(self.out.rgb.as_chunks_mut::<3>().0);
        for (((buf, shown), (sharp, bytes)), (&(attack, release), &gain)) in
            pixels.zip(rest).zip(self.d.tc.iter().zip(&self.d.gains))
        {
            let (up, down) = (step(dt, attack), step(dt, release));
            for (((target, smooth), spark), byte) in
                buf.iter().zip(shown.iter_mut()).zip(sharp).zip(bytes)
            {
                let gap = target - *smooth;
                *smooth += gap * if gap > 0.0 { up } else { down };
                let lit = 1.0 - (1.0 - smooth.min(1.0)) * (1.0 - spark.min(1.0));
                *byte = to_byte(lit * gain, gamma);
            }
        }
        self.out.t = t;
        &self.out
    }
}
