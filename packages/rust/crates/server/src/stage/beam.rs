//! The beam of a light that has a front, such as a flood light:
//! `docs/stage.md`, "Pixels".

use crate::stage::files::{Placement, Stage};
use crate::stage::fx::Pixel;

/// A beam that reaches no wall, floor or ceiling ends this far from its light,
/// in metres. Outdoors, only the ground stops a beam.
pub(crate) const THROW: f64 = 4.0;

/// Outdoors, a beam closer to level than this lights no surface that the
/// eye sees. The sine of 30 degrees: a flood light of a garden 16 degrees
/// up lit nothing.
const LEVEL: f64 = 0.5;

/// The far end of the beam of each pixel, in pixel order, or `None` for a
/// level beam that lights no surface. Empty when the placement gives no
/// `facings`, or when its pixels do not follow the joints of a chain.
pub(crate) fn ends(
    stage: &Stage,
    place: &Placement,
    units: Option<u32>,
    pixels: &[Pixel],
) -> Vec<Option<[f64; 3]>> {
    let (Some(path), Some(facings)) = (place.path.as_deref(), place.facings.as_deref()) else {
        return Vec::new();
    };
    let joints = path.len();
    if units.and_then(|u| usize::try_from(u).ok()) != Some(joints)
        || facings.len() != joints
        || pixels.is_empty()
    {
        return Vec::new();
    }
    let n = pixels.len();
    (0..n)
        .map(|i| {
            // The pixel to joint rule of `room::chain`.
            let k = i * joints / n;
            match (path.get(k), facings.get(k)) {
                (Some(from), Some(facing)) => end(stage, *from, *facing),
                _ => pixels.get(i).map(|p| p.pos),
            }
        })
        .collect()
}

/// Where a beam from `from` along `facing` meets the bounds of the area.
/// `None` outdoors for a beam that is close to level.
pub(crate) fn end(stage: &Stage, from: [f64; 3], facing: [f64; 3]) -> Option<[f64; 3]> {
    let norm = facing[0].hypot(facing[1]).hypot(facing[2]);
    if norm == 0.0 || !norm.is_finite() {
        return Some(from);
    }
    let d = facing.map(|x| x / norm);
    if stage.outdoor && d[2].abs() < LEVEL {
        return None;
    }
    let mut nearest: Option<f64> = None;
    for (axis, ((dir, at), size)) in d.into_iter().zip(from).zip(stage.size).enumerate() {
        // Outdoors, the ground alone bounds the area.
        if stage.outdoor && axis < 2 {
            continue;
        }
        let wall = match dir {
            x if x > 0.0 && !stage.outdoor => size,
            x if x < 0.0 => 0.0,
            _ => continue,
        };
        let s = (wall - at) / dir;
        if s > 0.0 {
            nearest = Some(nearest.map_or(s, |n| n.min(s)));
        }
    }
    let reach = match nearest {
        Some(s) if stage.outdoor => s.min(THROW),
        Some(s) => s,
        None => THROW,
    };
    let mut out = from;
    for (o, dir) in out.iter_mut().zip(d) {
        *o += dir * reach;
    }
    Some(out)
}
