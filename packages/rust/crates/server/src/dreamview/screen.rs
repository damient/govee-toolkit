//! The screen mappings: the areas of the image that feed each zone.
//! `docs/dreamview.md`, "Mapping".

use super::color::{Area, BLACK, Content, Rgb, mean};
use super::settings::Grid;
use super::source::Image;
use crate::stage::fx::Bounds;
use crate::stage::{ObjectKind, RoomPixels, Stage};

/// Half the side of the area around the point of a room pixel, in shares
/// of the image.
const ROOM_RADIUS: f32 = 0.04;

/// The direction of the width of the screen in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Axis {
    X,
    Y,
}

/// The screen in the room, in metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScreenBox {
    /// The center of the screen.
    pub(crate) position: [f64; 3],
    /// Width, then height.
    pub(crate) size: [f64; 2],
    pub(crate) axis: Axis,
    /// 1.0 when the front faces the far end of the axis across the width
    /// (`y` for `Axis::X`), -1.0 when it faces the origin.
    pub(crate) front: f64,
}

/// 1.0 when `middle` is past `at`.
fn toward(middle: f64, at: f64) -> f64 {
    if middle >= at { 1.0 } else { -1.0 }
}

impl ScreenBox {
    /// The block of kind `screen` of `stage`. Its front takes `facing`, or
    /// faces the middle of the room across its thinner side on the floor.
    /// The room editor of Studio draws the front with the same rule.
    pub(crate) fn of(stage: &Stage) -> Option<Self> {
        let block = stage
            .objects
            .iter()
            .find(|o| o.kind == ObjectKind::Screen)?;
        let [wide, deep, high] = block.size;
        let corner = block.position;
        let position = [
            corner[0] + wide / 2.0,
            corner[1] + deep / 2.0,
            corner[2] + high / 2.0,
        ];
        let [room_x, room_y, _] = stage.size;
        let [fx, fy, _] = block.facing.unwrap_or([0.0; 3]);
        // The width runs across the facing. With no facing, along the longer
        // side on the floor.
        let (axis, front) = if fx.abs() > fy.abs() {
            (Axis::Y, fx.signum())
        } else if fy.abs() > 0.0 {
            (Axis::X, fy.signum())
        } else if wide >= deep {
            (Axis::X, toward(room_y / 2.0, position[1]))
        } else {
            (Axis::Y, toward(room_x / 2.0, position[0]))
        };
        let width = match axis {
            Axis::X => wide,
            Axis::Y => deep,
        };
        Some(Self {
            position,
            size: [width, high],
            axis,
            front,
        })
    }
}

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

    /// Each pixel of the room goes onto `screen`, or onto the default screen
    /// when the room has none. A zone takes the areas of the pixels it
    /// covers. A light with no pixel in the room stays black.
    pub(crate) fn room(room: &RoomPixels, screen: Option<ScreenBox>, targets: &[Target]) -> Self {
        let screen = screen.unwrap_or_else(|| default_screen(&room.bounds));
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
                    let (u, v) = project(pixel.pos, &screen);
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

/// A screen of 1.2 m by 0.7 m at the middle of the wall at `y` = 0, its center
/// 1.2 m up or at the middle of a lower room.
pub(crate) fn default_screen(bounds: &Bounds) -> ScreenBox {
    let [x, y, z] = bounds.center;
    let [_, near, _] = bounds.lo;
    ScreenBox {
        position: [x, near, 1.2_f64.min(z)],
        size: [1.2, 0.7],
        axis: Axis::X,
        front: toward(y, near),
    }
}

/// The point of the image for `pos`, `(u, v)` from the top left. The viewer
/// stands in front of the screen. A point past an edge of the screen takes
/// that edge.
#[allow(clippy::cast_possible_truncation)]
pub(crate) fn project(pos: [f64; 3], screen: &ScreenBox) -> (f32, f32) {
    let [sx, sy, sz] = screen.position;
    let [px, py, pz] = pos;
    // The right of a viewer who faces the screen.
    let right = match screen.axis {
        Axis::X => (px - sx) * -screen.front,
        Axis::Y => (py - sy) * screen.front,
    };
    let [width, height] = screen.size;
    let u = (0.5 + right / width).clamp(0.0, 1.0);
    let v = (0.5 - (pz - sz) / height).clamp(0.0, 1.0);
    (u as f32, v as f32)
}
