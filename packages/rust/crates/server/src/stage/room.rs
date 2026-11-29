//! The pixels of a room: one per zone that a device streams.
//! `docs/stage.md`, "Pixels".

// The geometry keeps the one-letter names of `room.mjs`.
#![allow(clippy::many_single_char_names)]

use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::stage::files::{Placement, Stage};
use crate::stage::fx::{Bounds, Kind, Pixel};

/// The lamp size: an estimate, in no device file. Only the look of a spatial
/// effect across a lamp depends on it.
const LAMP_RADIUS: f64 = 0.06;
const LAMP_HEIGHT: f64 = 0.28;

/// What the device file of a light gives the layout. The server reads it
/// from the catalog.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceFacts {
    /// `family` of the device file.
    #[serde(default)]
    pub family: Option<String>,
    /// `capabilities.segments.native_pixels`.
    #[serde(default)]
    pub native_pixels: Option<u32>,
    /// `measurements.segment_grid`: `[columns, rows]`.
    #[serde(default)]
    pub segment_grid: Option<[u32; 2]>,
    /// `measurements.segment_chain`: `snake` reverses each odd ring.
    #[serde(default)]
    pub segment_chain: Option<String>,
    /// `measurements.zone_0_end`: `top` puts zone 0 at the top.
    #[serde(default)]
    pub zone_0_end: Option<String>,
}

/// A light of the room, as `rooms.json` lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLight {
    /// The device id.
    pub device: String,
    /// The facts of its device file. Empty when the model is unknown.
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
    /// Its pixels, in zone order. `light` is the index of this light in
    /// [`RoomPixels::lights`], `seed` the index of the pixel in the room.
    pub pixels: Vec<Pixel>,
}

/// The pixels of a room.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RoomPixels {
    /// The placed lights, in the order of the placements of the layout.
    pub lights: Vec<LightPixels>,
    /// The box around every pixel.
    pub bounds: Bounds,
}

/// One pixel, as `GET /stages/{room}/pixels` sends it.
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
    /// The kind of the fixture.
    pub kind: Kind,
    /// The device id.
    pub light: &'a str,
    /// The index of the pixel in the room.
    pub seed: u32,
}

impl RoomPixels {
    /// Builds the pixels of the placed lights of `lights`, in the order of
    /// the placements in `stage`. A light without a placement in `stage` is
    /// "to place" and has no pixel. A placement of a device that is not in
    /// `lights` has no pixel.
    #[must_use]
    pub fn build(stage: &Stage, lights: &[RoomLight]) -> Self {
        let mut out = Self::default();
        let mut seed = 0u32;
        for place in &stage.lights {
            let Some(light) = lights.iter().find(|l| l.device == place.device) else {
                continue;
            };
            let Some((kind, raw)) = pixels_of(place, &light.facts) else {
                continue;
            };
            let index = u32::try_from(out.lights.len()).unwrap_or(u32::MAX);
            let pixels = raw
                .into_iter()
                .map(|r| {
                    let p = r.into_pixel(kind, index, seed);
                    seed += 1;
                    p
                })
                .collect();
            out.lights.push(LightPixels {
                device: light.device.clone(),
                kind,
                pixels,
            });
        }
        out.bounds = bounds(out.lights.iter().flat_map(|l| &l.pixels).map(|p| p.pos));
        out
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

/// A pixel before its light and seed are known.
struct Raw {
    pos: [f64; 3],
    u: f64,
    h: f64,
    angle: f64,
    ring: u32,
    col: u32,
}

impl Raw {
    fn into_pixel(self, kind: Kind, light: u32, seed: u32) -> Pixel {
        Pixel {
            pos: self.pos,
            u: self.u,
            h: self.h,
            angle: self.angle,
            ring: self.ring,
            col: self.col,
            kind,
            light,
            seed,
        }
    }
}

fn pixels_of(place: &Placement, facts: &DeviceFacts) -> Option<(Kind, Vec<Raw>)> {
    let first = place
        .position
        .or_else(|| place.path.as_ref()?.first().copied())?;
    let native = facts.native_pixels.filter(|n| *n > 0);
    let bulb = facts.family.as_deref().is_some_and(|f| f.contains("bulb"));
    let Some(native) = native.filter(|_| !bulb) else {
        let one = Raw {
            pos: first,
            u: 0.5,
            h: 0.5,
            angle: 0.0,
            ring: 0,
            col: 0,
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
        && path.len() >= 2
    {
        return Some((Kind::Strip, strip(path, native)));
    }
    let point = (0..native)
        .map(|i| Raw {
            pos: first,
            u: (f64::from(i) + 0.5) / f64::from(native),
            h: 0.5,
            angle: 0.0,
            ring: 0,
            col: i,
        })
        .collect();
    Some((Kind::Point, point))
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: [f64; 3], k: f64) -> [f64; 3] {
    a.map(|x| x * k)
}
fn len(a: [f64; 3]) -> f64 {
    a[0].hypot(a[1]).hypot(a[2])
}
fn unit(a: [f64; 3]) -> [f64; 3] {
    let n = len(a);
    mul(a, 1.0 / if n == 0.0 { 1.0 } else { n })
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn lamp(
    place: &Placement,
    base: [f64; 3],
    [cols, rows]: [u32; 2],
    facts: &DeviceFacts,
) -> Vec<Raw> {
    let up = unit(place.up.unwrap_or([0.0, 0.0, 1.0]));
    let facing = unit(place.facing.unwrap_or([1.0, 0.0, 0.0]));
    let side = cross(up, facing);
    let snake = facts.segment_chain.as_deref() == Some("snake");
    let top = facts.zone_0_end.as_deref() == Some("top");
    (0..cols * rows)
        .map(|z| {
            let mut r = z / cols;
            let mut a = z % cols;
            if snake && r % 2 == 1 {
                a = cols - 1 - a;
            }
            if top {
                r = rows - 1 - r;
            }
            // Counter-clockwise about `up`, from `facing`: the turn direction
            // is an assumption.
            let angle = TAU * f64::from(a) / f64::from(cols);
            let h = (f64::from(r) + 0.5) / f64::from(rows);
            let ring = add(
                mul(facing, LAMP_RADIUS * angle.cos()),
                mul(side, LAMP_RADIUS * angle.sin()),
            );
            let pos = add(add(base, mul(up, LAMP_HEIGHT * h)), ring);
            let u = (f64::from(r) + f64::from(a) / f64::from(cols)) / f64::from(rows);
            Raw {
                pos,
                u,
                h,
                angle,
                ring: r,
                col: a,
            }
        })
        .collect()
}

fn strip(points: &[[f64; 3]], n: u32) -> Vec<Raw> {
    let seg: Vec<f64> = points
        .windows(2)
        .map(|w| match w {
            [a, b] => len(sub(*b, *a)),
            _ => 0.0,
        })
        .collect();
    let total: f64 = seg.iter().sum();
    (0..n)
        .map(|i| {
            let u = (f64::from(i) + 0.5) / f64::from(n);
            let mut s = u * total;
            let mut k = 0;
            while k + 1 < seg.len() && s > seg.get(k).copied().unwrap_or(0.0) {
                s -= seg.get(k).copied().unwrap_or(0.0);
                k += 1;
            }
            let a = points.get(k).copied().unwrap_or_default();
            let b = points.get(k + 1).copied().unwrap_or(a);
            let l = seg.get(k).copied().filter(|l| *l != 0.0).unwrap_or(1.0);
            let pos = add(a, mul(sub(b, a), s / l));
            Raw {
                pos,
                u,
                h: 0.5,
                angle: u * TAU,
                ring: 0,
                col: i,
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
