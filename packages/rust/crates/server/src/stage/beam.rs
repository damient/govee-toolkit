//! The beam of a light with a front: `docs/stage.md`, "Beams".

use crate::stage::files::{Placement, Stage};
use crate::stage::fx::Pixel;
use crate::stage::room::joint_of;
use crate::stage::vec3;

/// The length of a beam that meets no surface, in metres.
pub(crate) const THROW: f64 = 4.0;

/// Outdoors, a beam closer to level than this sine (30 degrees) lights no
/// surface in view. A garden flood light 16 degrees up lit nothing.
const LEVEL: f64 = 0.5;

/// `None` for a level beam outdoors. Empty off a chain with `facings`.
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
            let k = joint_of(i, joints, n);
            match (path.get(k), facings.get(k)) {
                (Some(from), Some(facing)) => end(stage, *from, *facing),
                _ => pixels.get(i).map(|p| p.pos),
            }
        })
        .collect()
}

/// Where the beam meets the bounds of the area. `None`: see [`LEVEL`].
pub(crate) fn end(stage: &Stage, from: [f64; 3], facing: [f64; 3]) -> Option<[f64; 3]> {
    let norm = vec3::len(facing);
    if norm == 0.0 || !norm.is_finite() {
        return Some(from);
    }
    let d = vec3::mul(facing, 1.0 / norm);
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
    Some(vec3::add(from, vec3::mul(d, reach)))
}
