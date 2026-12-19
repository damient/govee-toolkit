//! The pixels, the context and the settings that a scene derives from a room.

use super::beams;
use super::math::{Timeline, Tone};
use crate::stage::fx::{Context, Kind, LightInfo, Pixel};
use crate::stage::music::Music;
use crate::stage::room::RoomPixels;
use crate::stage::scene::{LightSettings, Master, Scene};

#[derive(Debug, Clone)]
pub(super) struct Derived {
    /// After `zoom`. A pixel with a beam gives one sample per place of
    /// [`beams::samples`].
    pub(super) pixels: Vec<Pixel>,
    /// The pixel of the room of each sample. Empty when no light has a beam.
    pub(super) owner: Vec<usize>,
    pub(super) ctx: Context,
    pub(super) palette: Timeline,
    pub(super) master: Master,
    /// One per light, in room order.
    pub(super) tones: Vec<Tone>,
}

impl Derived {
    #[allow(clippy::cast_possible_truncation)]
    pub(super) fn new(scene: &Scene, room: &RoomPixels, music: &Music) -> Self {
        let master = scene.master();
        let mut d = Self {
            pixels: Vec::with_capacity(room.len()),
            owner: Vec::new(),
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
            tones: Vec::with_capacity(room.lights.len()),
        };
        let none = LightSettings::default();
        let mut owned = 0;
        for l in &room.lights {
            let set = scene.lights.get(&l.device).unwrap_or(&none);
            let mut center = [0.0f64; 3];
            for p in &l.pixels {
                for (c, x) in center.iter_mut().zip(p.pos) {
                    *c += x;
                }
            }
            #[allow(clippy::cast_precision_loss)]
            let n = l.pixels.len().max(1) as f64;
            center = center.map(|c| c / n);
            // A lamp is small against the room: without `zoom`, a wave
            // crosses it in one frame.
            let zoom = set
                .zoom
                .unwrap_or(if l.kind == Kind::Lamp { 5.0 } else { 1.0 });
            d.tones.push(Tone {
                gain: (set.gain.unwrap_or(1.0) * master.gain) as f32,
                attack: set.attack.unwrap_or(master.attack),
                release: set.release.unwrap_or(master.release),
            });
            let first = d.pixels.len();
            for (k, p) in l.pixels.iter().enumerate() {
                for place in beams::samples(p, &l.beams, k) {
                    let mut q = *p;
                    q.level = matches!(l.beams.get(k), Some(None));
                    for ((v, c), o) in q.pos.iter_mut().zip(center).zip(place) {
                        *v = c + (o - c) * zoom;
                    }
                    d.pixels.push(q);
                    d.owner.push(owned + k);
                }
            }
            owned += l.pixels.len();
            d.ctx.lights.push(LightInfo {
                id: l.device.clone(),
                kind: l.kind,
                center,
                pixels: u32::try_from(d.pixels.len() - first).unwrap_or(u32::MAX),
            });
        }
        if d.owner.len() == owned {
            d.owner.clear();
        }
        d
    }
}
