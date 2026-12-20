//! The pixels of a room: `docs/stage.md`, "Pixels".

#![allow(clippy::many_single_char_names)]

use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::stage::beam;
use crate::stage::files::{Placement, Stage};
use crate::stage::fx::{Bounds, Kind, Pixel};
use crate::stage::vec3::{add, cross, len, mul, sub, unit};

const LAMP_RADIUS: f64 = 0.06;
const LAMP_HEIGHT: f64 = 0.28;

/// What the device file of a light gives the layout.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceFacts {
    /// One pixel, whatever `native_pixels` gives.
    #[serde(default)]
    pub bulb: bool,
    /// `capabilities.segments.native_pixels`.
    #[serde(default)]
    pub native_pixels: Option<u32>,
    /// `[columns, rows]`.
    #[serde(default)]
    pub segment_grid: Option<[u32; 2]>,
    /// `measurements.segment_chain` is `snake`.
    #[serde(default)]
    pub snake: bool,
    /// `measurements.zone_0_end` is `top`.
    #[serde(default)]
    pub zone_0_top: bool,
    /// `geometry.units`: separate lights on one cable. Each joint of the path
    /// is one light.
    #[serde(default)]
    pub units: Option<u32>,
}

/// A light of the room, as `rooms.json` lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLight {
    /// The device id.
    pub device: String,
    /// Empty when the model is unknown.
    #[serde(default)]
    pub facts: DeviceFacts,
}

/// The pixels of one light.
#[derive(Debug, Clone, PartialEq)]
pub struct LightPixels {
    /// The device id.
    pub device: String,
    /// The kind of its pixels.
    pub kind: Kind,
    /// Its pixels, in zone order.
    pub pixels: Vec<Pixel>,
    /// The far end of the beam of each pixel, in pixel order, or `None` for a
    /// level beam outdoors. Empty for a light without `facings`.
    pub beams: Vec<Option<[f64; 3]>>,
}

/// The pixels of a room.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoomPixels {
    /// The placed lights, in the order of the placements of the layout.
    pub lights: Vec<LightPixels>,
    /// The box around every pixel.
    pub bounds: Bounds,
}

/// One pixel of `GET /stages/{room}/pixels`.
#[derive(Debug, Clone, Serialize)]
pub struct PixelRecord<'a> {
    /// Metres.
    pub pos: [f64; 3],
    /// 0 to 1 along the fixture.
    pub u: f64,
    /// 0 to 1 up a lamp.
    pub h: f64,
    /// Radians about a lamp.
    pub angle: f64,
    /// The ring of a lamp.
    pub ring: u32,
    /// The column of a lamp, or the index along a strip.
    pub col: u32,
    /// The kind of its pixels.
    pub kind: Kind,
    /// The device id.
    pub light: &'a str,
    /// The index of the pixel in the room.
    pub seed: u32,
}

impl RoomPixels {
    /// In the order of the placements in `stage`.
    #[must_use]
    pub fn build(stage: &Stage, lights: &[RoomLight]) -> Self {
        let mut out = Vec::new();
        let mut seed = 0u32;
        for place in &stage.lights {
            let Some(light) = lights.iter().find(|l| l.device == place.device) else {
                continue;
            };
            let Some((kind, mut pixels)) = pixels_of(place, &light.facts) else {
                continue;
            };
            let index = u32::try_from(out.len()).unwrap_or(u32::MAX);
            for p in &mut pixels {
                p.light = index;
                p.seed = seed;
                seed += 1;
            }
            out.push(LightPixels {
                device: light.device.clone(),
                kind,
                beams: beam::ends(stage, place, light.facts.units, &pixels),
                pixels,
            });
        }
        Self::from_lights(out)
    }

    /// Keeps the `light` and the `seed` of each pixel as given.
    #[must_use]
    pub fn from_lights(lights: Vec<LightPixels>) -> Self {
        let bounds = bounds(lights.iter().flat_map(|l| &l.pixels).map(|p| p.pos));
        Self { lights, bounds }
    }

    /// Every pixel, in room order.
    pub fn pixels(&self) -> impl Iterator<Item = &Pixel> {
        self.lights.iter().flat_map(|l| &l.pixels)
    }

    /// The pixel count of the room.
    #[must_use]
    pub fn len(&self) -> usize {
        self.lights.iter().map(|l| l.pixels.len()).sum()
    }

    /// `true` when no light is placed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Every pixel as a record, in room order.
    #[must_use]
    pub fn records(&self) -> Vec<PixelRecord<'_>> {
        self.lights
            .iter()
            .flat_map(|l| {
                l.pixels.iter().map(|p| PixelRecord {
                    pos: p.pos,
                    u: p.u,
                    h: p.h,
                    angle: p.angle,
                    ring: p.ring,
                    col: p.col,
                    kind: p.kind,
                    light: &l.device,
                    seed: p.seed,
                })
            })
            .collect()
    }
}

/// Each `light` and `seed` is 0.
fn pixels_of(place: &Placement, facts: &DeviceFacts) -> Option<(Kind, Vec<Pixel>)> {
    let first = place
        .position
        .or_else(|| place.path.as_ref()?.first().copied())?;
    let native = facts.native_pixels.filter(|n| *n > 0);
    let Some(native) = native.filter(|_| !facts.bulb) else {
        let one = Pixel {
            pos: first,
            u: 0.5,
            h: 0.5,
            angle: 0.0,
            ring: 0,
            col: 0,
            kind: Kind::Bulb,
            light: 0,
            seed: 0,
            level: false,
        };
        return Some((Kind::Bulb, vec![one]));
    };
    if let (Some(grid), Some(base)) = (facts.segment_grid, place.position)
        && grid[0] > 0
        && grid[1] > 0
    {
        return Some((Kind::Lamp, lamp(place, base, grid, facts)));
    }
    if let Some(path) = place.path.as_deref()
        && facts.units.and_then(|n| usize::try_from(n).ok()) == Some(path.len())
    {
        return Some((Kind::Strip, chain(path, native)));
    }
    if let (Some(path), Some(knots)) = (place.path.as_deref(), place.along.as_deref())
        && path.len() >= 2
        && knots.len() == path.len()
    {
        return Some((Kind::Strip, sections(path, knots, native)));
    }
    if let Some(path) = place.path.as_deref()
        && path.len() >= 2
    {
        return Some((Kind::Strip, strip(path, native)));
    }
    let point = (0..native)
        .map(|i| Pixel {
            pos: first,
            u: (f64::from(i) + 0.5) / f64::from(native),
            h: 0.5,
            angle: 0.0,
            ring: 0,
            col: i,
            kind: Kind::Point,
            light: 0,
            seed: 0,
            level: false,
        })
        .collect();
    Some((Kind::Point, point))
}

fn lamp(
    place: &Placement,
    base: [f64; 3],
    [cols, rows]: [u32; 2],
    facts: &DeviceFacts,
) -> Vec<Pixel> {
    let up = unit(place.up.unwrap_or([0.0, 0.0, 1.0]));
    let facing = unit(place.facing.unwrap_or([1.0, 0.0, 0.0]));
    let side = cross(up, facing);
    (0..cols * rows)
        .map(|z| {
            let mut r = z / cols;
            let mut a = z % cols;
            if facts.snake && r % 2 == 1 {
                a = cols - 1 - a;
            }
            if facts.zone_0_top {
                r = rows - 1 - r;
            }
            // Counter-clockwise about `up`: an assumption, not measured.
            let angle = TAU * f64::from(a) / f64::from(cols);
            let h = (f64::from(r) + 0.5) / f64::from(rows);
            let ring = add(
                mul(facing, LAMP_RADIUS * angle.cos()),
                mul(side, LAMP_RADIUS * angle.sin()),
            );
            let pos = add(add(base, mul(up, LAMP_HEIGHT * h)), ring);
            let u = (f64::from(r) + f64::from(a) / f64::from(cols)) / f64::from(rows);
            Pixel {
                pos,
                u,
                h,
                angle,
                ring: r,
                col: a,
                kind: Kind::Lamp,
                light: 0,
                seed: 0,
                level: false,
            }
        })
        .collect()
}

/// The joint that pixel `i` of `n` sits at, on a chain of `joints` lights.
/// The beams of a chain follow the same rule.
pub(crate) fn joint_of(i: usize, joints: usize, n: usize) -> usize {
    i * joints / n
}

/// The pixels share the lights in zone order: light k holds the pixels from
/// `k * n / units` on, at its joint.
fn chain(joints: &[[f64; 3]], n: u32) -> Vec<Pixel> {
    let units = joints.len().max(1);
    (0..n)
        .map(|i| {
            let u = (f64::from(i) + 0.5) / f64::from(n);
            let k = joint_of(
                usize::try_from(i).unwrap_or(0),
                units,
                usize::try_from(n).unwrap_or(1),
            );
            Pixel {
                pos: joints.get(k).copied().unwrap_or_default(),
                u,
                h: 0.5,
                angle: u * TAU,
                ring: 0,
                col: i,
                kind: Kind::Strip,
                light: 0,
                seed: 0,
                level: false,
            }
        })
        .collect()
}

/// The pixels spread evenly along the length of `points`.
fn strip(points: &[[f64; 3]], n: u32) -> Vec<Pixel> {
    let mut knots = vec![0.0];
    for w in points.windows(2) {
        if let [a, b] = w {
            knots.push(knots.last().copied().unwrap_or(0.0) + len(sub(*b, *a)));
        }
    }
    let total = knots.last().copied().unwrap_or(0.0);
    if total > 0.0 {
        for k in &mut knots {
            *k /= total;
        }
    }
    along(points, &knots, n, |i| (f64::from(i) + 0.5) / f64::from(n))
}

/// The pixels of a light whose joints give their place along it: pixel `i`
/// sits at `i / (n - 1)`, between the two joints that hold that place.
fn sections(points: &[[f64; 3]], knots: &[f64], n: u32) -> Vec<Pixel> {
    let last = f64::from(n.saturating_sub(1).max(1));
    along(points, knots, n, |i| f64::from(i) / last)
}

/// `knots` holds one place per joint, 0 to 1, in order. `place` gives the
/// place of pixel `i`. A place outside the knots stays at the nearest end.
fn along(points: &[[f64; 3]], knots: &[f64], n: u32, place: impl Fn(u32) -> f64) -> Vec<Pixel> {
    let first = points.first().copied().unwrap_or_default();
    (0..n)
        .map(|i| {
            let s = place(i);
            let mut k = 0;
            while k + 2 < knots.len().min(points.len())
                && s > knots.get(k + 1).copied().unwrap_or(f64::INFINITY)
            {
                k += 1;
            }
            let a = points.get(k).copied().unwrap_or(first);
            let b = points.get(k + 1).copied().unwrap_or(a);
            let (ka, kb) = (
                knots.get(k).copied().unwrap_or(0.0),
                knots.get(k + 1).copied().unwrap_or(1.0),
            );
            let f = if kb > ka {
                ((s - ka) / (kb - ka)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let u = (f64::from(i) + 0.5) / f64::from(n);
            Pixel {
                pos: add(a, mul(sub(b, a), f)),
                u,
                h: 0.5,
                angle: u * TAU,
                ring: 0,
                col: i,
                kind: Kind::Strip,
                light: 0,
                seed: 0,
                level: false,
            }
        })
        .collect()
}

fn bounds(points: impl Iterator<Item = [f64; 3]>) -> Bounds {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let mut any = false;
    for p in points {
        any = true;
        for ((l, h), x) in lo.iter_mut().zip(&mut hi).zip(p) {
            *l = l.min(x);
            *h = h.max(x);
        }
    }
    if !any {
        return Bounds::default();
    }
    let mut center = [0.0; 3];
    for ((c, l), h) in center.iter_mut().zip(lo).zip(hi) {
        *c = l.midpoint(h);
    }
    Bounds { lo, hi, center }
}
