//! From the spots of the photo to the path: one unit for each LED, its point
//! where its ray meets the stage, the order along the light, and joints at an
//! even gap.

use super::Mark;
use super::camera::Camera;
use super::geom::{V3, add, mul, norm, sub};
use super::room::Room;

/// The gap between two joints of the path, in metres.
const JOINT_M: f64 = 0.1;
const MAX_JOINTS: usize = 400;
/// The spots of one LED lie within this radius on the photo, in pixels: from a
/// small start up to a large LED near the camera.
const RADII: std::ops::RangeInclusive<u32> = 3..=30;
/// A few spots more than LEDs: stray spots stay single.
const SPARE: f64 = 1.15;
/// How far in `t` the next LED along the light can be, as the camera shows a
/// run of LEDs in one hue.
const WINDOW: f64 = 0.12;
/// A unit this far from the middle of the light, in typical distances, is a
/// lamp or a reflection.
const STRAY: f64 = 3.0;

/// One LED: its pixel, its place along the light and its point in the room.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Unit {
    pub(crate) px: Mark,
    pub(crate) x: V3,
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied().unwrap_or(0.0)
}

/// The spots within `radius` pixels of each other, grouped: the mean pixel
/// and the median `t` of each group.
fn group(spots: &[Mark], radius: f64) -> Vec<Mark> {
    let mut left: Vec<Mark> = spots.to_vec();
    let mut out = Vec::new();
    while let Some(seed) = left.pop() {
        let (mut near, far): (Vec<Mark>, Vec<Mark>) = left
            .into_iter()
            .partition(|m| (m[0] - seed[0]).hypot(m[1] - seed[1]) < radius);
        left = far;
        near.push(seed);
        let n = near.len() as f64;
        let x = near.iter().map(|m| m[0]).sum::<f64>() / n;
        let y = near.iter().map(|m| m[1]).sum::<f64>() / n;
        out.push([x, y, median(near.iter().map(|m| m[2]).collect())]);
    }
    out
}

/// One group for each LED: the smallest radius that leaves about as many
/// groups as LEDs. Without an LED count, each spot is a group.
fn groups(spots: &[Mark], leds: Option<u32>) -> Vec<Mark> {
    let Some(leds) = leds else {
        return spots.to_vec();
    };
    let target = f64::from(leds) * SPARE;
    let mut out = spots.to_vec();
    for r in RADII {
        out = group(spots, f64::from(r));
        if (out.len() as f64) <= target {
            break;
        }
    }
    out
}

/// The units on the stage, without the ones far from the middle of the light.
pub(crate) fn units(spots: &[Mark], leds: Option<u32>, camera: &Camera, room: &Room) -> Vec<Unit> {
    let all: Vec<Unit> = groups(spots, leds)
        .into_iter()
        .filter_map(|px| {
            let x = room.hit(camera.eye(), camera.ray([px[0], px[1]]))?;
            Some(Unit { px, x })
        })
        .collect();
    let mid = [0, 1, 2].map(|i| {
        median(
            all.iter()
                .map(|u| u.x.get(i).copied().unwrap_or(0.0))
                .collect(),
        )
    });
    let typical = median(all.iter().map(|u| norm(sub(u.x, mid))).collect());
    all.into_iter()
        .filter(|u| norm(sub(u.x, mid)) <= STRAY * typical.max(0.05))
        .collect()
}

/// The median distance from a unit to its nearest unit: about the gap
/// between two LEDs.
fn gap(units: &[Unit]) -> f64 {
    median(
        units
            .iter()
            .map(|u| {
                units
                    .iter()
                    .map(|v| norm(sub(v.x, u.x)))
                    .filter(|d| *d > 0.0)
                    .fold(f64::INFINITY, f64::min)
            })
            .filter(|d| d.is_finite())
            .collect(),
    )
}

/// The units in their order along the light: from the controller, the unit
/// that is next in space and in hue, both counted in LED steps. A unit left
/// behind then costs a long way back, so the chain takes the units in turn.
pub(crate) fn chain(mut left: Vec<Unit>) -> Vec<Unit> {
    left.sort_by(|a, b| a.px[2].total_cmp(&b.px[2]));
    let step = gap(&left).max(1e-3);
    let per_t = left.len().max(2) as f64;
    let mut out: Vec<Unit> = Vec::with_capacity(left.len());
    while !left.is_empty() {
        let next = match out.last() {
            None => 0,
            Some(now) => left
                .iter()
                .enumerate()
                .filter(|(_, u)| (u.px[2] - now.px[2]).abs() <= WINDOW)
                .map(|(i, u)| {
                    let cost = norm(sub(u.x, now.x)) / step + (u.px[2] - now.px[2]).abs() * per_t;
                    (i, cost)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(0, |(i, _)| i),
        };
        out.push(left.remove(next));
    }
    out
}

pub(crate) fn length(points: &[V3]) -> f64 {
    points
        .windows(2)
        .map(|w| match w {
            [a, b] => norm(sub(*b, *a)),
            _ => 0.0,
        })
        .sum()
}

/// The mean of each point and its neighbours.
fn smooth(points: &[V3]) -> Vec<V3> {
    (0..points.len())
        .map(|i| {
            let around = points
                .get(i.saturating_sub(1)..(i + 2).min(points.len()))
                .unwrap_or_default();
            mul(
                around.iter().fold([0.0; 3], |s, p| add(s, *p)),
                1.0 / around.len().max(1) as f64,
            )
        })
        .collect()
}

/// Joints along `line` at an even gap of `step`.
fn resample(line: &[V3], step: f64) -> Vec<V3> {
    let mut out: Vec<V3> = line.first().copied().into_iter().collect();
    let mut carry = 0.0;
    for w in line.windows(2) {
        let [a, b] = [0, 1].map(|i| w.get(i).copied().unwrap_or_default());
        let gap = norm(sub(b, a));
        let mut s = step - carry;
        while s <= gap {
            out.push(add(a, mul(sub(b, a), s / gap)));
            s += step;
        }
        carry = (carry + gap) % step;
    }
    if let Some(last) = line.last() {
        out.push(*last);
    }
    out
}

/// The path through the units, in their order, with joints about 10 cm apart.
pub(crate) fn path(units: &[Unit]) -> Vec<V3> {
    let line = smooth(&units.iter().map(|u| u.x).collect::<Vec<_>>());
    let step = JOINT_M.max(length(&line) / MAX_JOINTS as f64);
    resample(&line, step)
}
