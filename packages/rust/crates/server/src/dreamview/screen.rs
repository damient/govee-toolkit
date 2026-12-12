//! The screen mappings: the areas of the image that feed each zone.
//! `docs/dreamview.md`, "Mapping".

use super::color::{Area, BLACK, Content, Rgb, mean};
use super::settings::{Grid, RoomMap, Wall};
use super::source::Image;
use crate::stage::RoomPixels;
use crate::stage::fx::Bounds;

/// Half the side of the area around the point of a room pixel, in shares
/// of the image.
const ROOM_RADIUS: f32 = 0.04;

/// A light that receives a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Target {
    pub(crate) device: String,
    pub(crate) zones: usize,
}

/// By light, in the order of the targets, then by zone: the areas of the
/// zone. A zone with no area is black.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Mapper {
    lights: Vec<Vec<Vec<Area>>>,
}

fn empty(targets: &[Target]) -> Vec<Vec<Vec<Area>>> {
    targets
        .iter()
        .map(|target| vec![Vec::new(); target.zones])
        .collect()
}

#[allow(clippy::cast_precision_loss)]
fn share(index: u32, count: u32) -> f32 {
    index as f32 / count as f32
}

impl Mapper {
    /// A zone takes the mean of its cells. A zone past the end of the light
    /// is dropped.
    pub(crate) fn grid(grid: &Grid, targets: &[Target]) -> Self {
        let mut lights = empty(targets);
        for cell in &grid.cells {
            let area = Area {
                x0: share(cell.col, grid.cols),
                y0: share(cell.row, grid.rows),
                x1: share(cell.col + 1, grid.cols),
                y1: share(cell.row + 1, grid.rows),
            };
            let Some(index) = targets.iter().position(|t| t.device == cell.device) else {
                continue;
            };
            let Some(zones) = lights.get_mut(index) else {
                continue;
            };
            for zone in cell.from..=cell.to {
                if let Some(slot) = usize::try_from(zone).ok().and_then(|z| zones.get_mut(z)) {
                    slot.push(area);
                }
            }
        }
        Self { lights }
    }

    /// Each pixel of the room goes onto `map.wall`. A zone takes the areas of
    /// the pixels it covers. A light with no pixel in the room stays black.
    pub(crate) fn room(room: &RoomPixels, map: &RoomMap, targets: &[Target]) -> Self {
        let mut lights = empty(targets);
        for (target, zones) in targets.iter().zip(&mut lights) {
            let Some(light) = room.lights.iter().find(|l| l.device == target.device) else {
                continue;
            };
            let count = light.pixels.len();
            if count == 0 {
                continue;
            }
            let total = zones.len();
            for (zone, areas) in zones.iter_mut().enumerate() {
                let from = zone * count / total;
                let to = ((zone + 1) * count / total).max(from + 1).min(count);
                for pixel in light.pixels.get(from..to).unwrap_or_default() {
                    let (u, v) = project(pixel.pos, &room.bounds, map.wall, map.mirror);
                    areas.push(Area {
                        x0: (u - ROOM_RADIUS).max(0.0),
                        y0: (v - ROOM_RADIUS).max(0.0),
                        x1: (u + ROOM_RADIUS).min(1.0),
                        y1: (v + ROOM_RADIUS).min(1.0),
                    });
                }
            }
        }
        Self { lights }
    }

    /// The colors of the light at `index`, in zone order.
    pub(crate) fn colors(&self, image: &Image, content: Content, index: usize) -> Vec<Rgb> {
        let Some(zones) = self.lights.get(index) else {
            return Vec::new();
        };
        zones
            .iter()
            .map(|areas| {
                if areas.is_empty() {
                    return BLACK;
                }
                let mut sum = BLACK;
                for area in areas {
                    for (s, c) in sum.iter_mut().zip(mean(image, content, *area)) {
                        *s += c;
                    }
                }
                #[allow(clippy::cast_precision_loss)]
                let count = areas.len() as f32;
                sum.map(|s| s / count)
            })
            .collect()
    }
}

fn along(p: f64, lo: f64, hi: f64) -> f64 {
    if hi - lo < 1e-6 {
        0.5
    } else {
        ((p - lo) / (hi - lo)).clamp(0.0, 1.0)
    }
}

/// The point of the image for `pos`, `(u, v)` from the top left. The viewer
/// stands in the room and faces `wall`. North is the wall at the far end of
/// `y`, east the one at the far end of `x`.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn project(pos: [f64; 3], bounds: &Bounds, wall: Wall, mirror: bool) -> (f32, f32) {
    let [x, y, z] = pos;
    let nx = along(x, bounds.lo[0], bounds.hi[0]);
    let ny = along(y, bounds.lo[1], bounds.hi[1]);
    let nz = along(z, bounds.lo[2], bounds.hi[2]);
    let u = match wall {
        Wall::North => nx,
        Wall::South => 1.0 - nx,
        Wall::East => 1.0 - ny,
        Wall::West => ny,
    };
    let u = if mirror { 1.0 - u } else { u };
    (u as f32, (1.0 - nz) as f32)
}
