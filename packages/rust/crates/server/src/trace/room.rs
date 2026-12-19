//! The surfaces of the stage that a ray from the camera can meet: the floor,
//! the walls and the ceiling of a room, and the blocks.

use serde::Deserialize;

use super::geom::{V3, add, mul};

/// A block of the stage, as a box: `position` is its lowest corner.
#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct Block {
    pub(crate) position: V3,
    pub(crate) size: V3,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Room {
    pub(crate) size: V3,
    /// An outdoor area has a floor and no walls.
    #[serde(default)]
    pub(crate) outdoor: bool,
    #[serde(default)]
    pub(crate) blocks: Vec<Block>,
}

/// The distance along `dir` at which the ray enters the box `lo` to `hi`, or
/// `None` when it misses it or starts inside it.
fn enter(origin: V3, dir: V3, lo: V3, hi: V3) -> Option<f64> {
    let mut near = f64::NEG_INFINITY;
    let mut far = f64::INFINITY;
    for i in 0..3 {
        let (o, d) = (origin.get(i).copied()?, dir.get(i).copied()?);
        let (a, b) = (lo.get(i).copied()?, hi.get(i).copied()?);
        if d.abs() < 1e-12 {
            if o < a || o > b {
                return None;
            }
            continue;
        }
        let (t0, t1) = ((a - o) / d, (b - o) / d);
        near = near.max(t0.min(t1));
        far = far.min(t0.max(t1));
    }
    (near <= far && near > 0.0).then_some(near)
}

/// The distance along `dir` at which the ray leaves the inside of the room.
fn leave(room: &Room, origin: V3, dir: V3) -> Option<f64> {
    let mut best = f64::INFINITY;
    for i in 0..3 {
        let (o, d) = (origin.get(i).copied()?, dir.get(i).copied()?);
        let side = room.size.get(i).copied()?;
        let planes: &[f64] = if room.outdoor {
            if i == 2 { &[0.0] } else { &[] }
        } else {
            &[0.0, side]
        };
        for plane in planes {
            let t = (plane - o) / d;
            if d.abs() > 1e-12 && t > 1e-9 && t < best {
                best = t;
            }
        }
    }
    best.is_finite().then_some(best)
}

impl Room {
    /// The first surface that the ray from `origin` along the unit `dir` meets.
    pub(crate) fn hit(&self, origin: V3, dir: V3) -> Option<V3> {
        let block = self
            .blocks
            .iter()
            .filter_map(|b| enter(origin, dir, b.position, add(b.position, b.size)))
            .fold(f64::INFINITY, f64::min);
        let t = block.min(leave(self, origin, dir).unwrap_or(f64::INFINITY));
        t.is_finite().then(|| add(origin, mul(dir, t)))
    }
}
