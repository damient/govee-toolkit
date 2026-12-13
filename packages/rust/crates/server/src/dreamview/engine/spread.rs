//! The room mapping of the music mode: `docs/dreamview.md`, "Room in music".

use std::f64::consts::TAU;

use super::super::color::{BLACK, Rgb};
use super::super::effects::{MIRROR_ABOVE, xorshift};
use super::super::screen::Target;
use super::super::settings::Direction;
use crate::player::zone_run;
use crate::stage::RoomPixels;

pub(crate) const STRIP_ZONES: usize = 32;

const RADIUS_ZONES: usize = MIRROR_ABOVE;

const FLAT: f64 = 0.01;

const SURROUND: f64 = 0.6;

const SURROUND_M: f64 = 1.5;

pub(crate) const TURN_BEATS: u64 = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    Width,
    Depth,
    Height,
    Radius,
    Around,
}

const LINES: [Line; 5] = [
    Line::Width,
    Line::Depth,
    Line::Height,
    Line::Radius,
    Line::Around,
];

type Places = Vec<Vec<Option<[f64; 3]>>>;

fn places(room: &RoomPixels, targets: &[Target]) -> Places {
    let place = |target: &Target| {
        let total = target.zones;
        let Some(light) = room.lights.iter().find(|l| l.device == target.device) else {
            return vec![None; total];
        };
        let count = light.pixels.len();
        (0..total)
            .map(|zone| {
                let run = light
                    .pixels
                    .get(zone_run(zone, total, count))
                    .unwrap_or_default();
                if run.is_empty() {
                    return None;
                }
                let mut sum = [0.0; 3];
                for pixel in run {
                    for (s, p) in sum.iter_mut().zip(pixel.pos) {
                        *s += p;
                    }
                }
                #[allow(clippy::cast_precision_loss)]
                let count = run.len() as f64;
                Some(sum.map(|s| s / count))
            })
            .collect()
    };
    targets.iter().map(place).collect()
}

fn range(places: &Places, of: impl Fn([f64; 3]) -> f64) -> (f64, f64) {
    places
        .iter()
        .flatten()
        .flatten()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &at| {
            (lo.min(of(at)), hi.max(of(at)))
        })
}

fn center(places: &Places) -> [f64; 2] {
    let (x0, x1) = range(places, |p| p[0]);
    let (y0, y1) = range(places, |p| p[1]);
    [f64::midpoint(x0, x1), f64::midpoint(y0, y1)]
}

fn value(line: Line, at: [f64; 3], middle: [f64; 2]) -> f64 {
    let (dx, dy) = (at[0] - middle[0], at[1] - middle[1]);
    match line {
        Line::Width => at[0],
        Line::Depth => at[1],
        Line::Height => at[2],
        Line::Radius => dx.hypot(dy),
        Line::Around => dy.atan2(dx).rem_euclid(TAU),
    }
}

fn span(places: &Places, line: Line) -> f64 {
    let middle = center(places);
    let line = if line == Line::Around {
        Line::Radius
    } else {
        line
    };
    let (lo, hi) = range(places, |at| value(line, at, middle));
    hi - lo
}

fn best(places: &Places) -> Line {
    let [width, depth, height] = [Line::Width, Line::Depth, Line::Height].map(|l| span(places, l));
    let (short, long) = (width.min(depth), width.max(depth));
    if short >= SURROUND_M && short >= SURROUND * long {
        return Line::Around;
    }
    if height > long {
        Line::Height
    } else if depth > width {
        Line::Depth
    } else {
        Line::Width
    }
}

/// By light, then by zone: the strip zone that the zone shows. `None` is black.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Map {
    zones: usize,
    lights: Vec<Vec<Option<usize>>>,
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn map(places: &Places, line: Line) -> Map {
    let zones = if line == Line::Radius {
        RADIUS_ZONES
    } else {
        STRIP_ZONES
    };
    let middle = center(places);
    let (lo, hi) = range(places, |at| value(line, at, middle));
    let last = (zones - 1) as f64;
    let zone = |at: [f64; 3]| {
        let v = value(line, at, middle);
        let index = if line == Line::Around {
            (v / TAU * zones as f64).floor() as usize
        } else if hi - lo < FLAT {
            zones / 2
        } else {
            ((v - lo) / (hi - lo) * last).round() as usize
        };
        index.min(zones - 1)
    };
    let lights = places
        .iter()
        .map(|light| light.iter().map(|at| at.map(zone)).collect())
        .collect();
    Map { zones, lights }
}

fn gap(line: Line, a: f64, b: f64) -> f64 {
    let d = (a - b).abs();
    if line == Line::Around {
        d.min(TAU - d)
    } else {
        d
    }
}

fn slots(places: &Places, line: Line) -> Map {
    let middle = center(places);
    let single = |light: &Vec<Option<[f64; 3]>>| match light.as_slice() {
        [Some(at)] => Some(*at),
        _ => None,
    };
    let mut marks: Vec<f64> = places
        .iter()
        .filter_map(single)
        .map(|at| value(line, at, middle))
        .collect();
    if marks.len() < 2 {
        marks = places
            .iter()
            .flatten()
            .flatten()
            .map(|at| value(line, *at, middle))
            .collect();
    }
    marks.sort_by(f64::total_cmp);
    marks.dedup_by(|later, kept| *later - *kept < FLAT);
    let zone = |at: [f64; 3]| {
        let v = value(line, at, middle);
        let near = marks
            .iter()
            .enumerate()
            .min_by(|a, b| gap(line, *a.1, v).total_cmp(&gap(line, *b.1, v)));
        near.map_or(0, |(index, _)| index)
    };
    let lights = places
        .iter()
        .map(|light| light.iter().map(|at| at.map(zone)).collect())
        .collect();
    Map {
        zones: marks.len().max(1),
        lights,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Spread {
    maps: Vec<Map>,
    at: usize,
    /// `None` before the first tick.
    since: Option<u64>,
    seed: u64,
}

impl Spread {
    pub(crate) fn room(
        room: &RoomPixels,
        direction: Direction,
        targets: &[Target],
        by_light: bool,
    ) -> Self {
        let found = places(room, targets);
        let lines = match direction {
            Direction::Auto => vec![best(&found)],
            Direction::Width => vec![Line::Width],
            Direction::Depth => vec![Line::Depth],
            Direction::Height => vec![Line::Height],
            Direction::Radius => vec![Line::Radius],
            Direction::Around => vec![Line::Around],
            Direction::Random => {
                let apart: Vec<Line> = LINES
                    .into_iter()
                    .filter(|&l| span(&found, l) >= FLAT)
                    .collect();
                if apart.is_empty() {
                    vec![Line::Width]
                } else {
                    apart
                }
            }
        };
        Self {
            maps: lines
                .into_iter()
                .map(|line| {
                    if by_light {
                        slots(&found, line)
                    } else {
                        map(&found, line)
                    }
                })
                .collect(),
            at: 0,
            since: None,
            seed: 0x9e37_79b9_7f4a_7c15,
        }
    }

    pub(crate) fn zones(&self) -> usize {
        self.maps.get(self.at).map_or(STRIP_ZONES, |map| map.zones)
    }

    pub(crate) fn turn(&mut self, beats: u64) {
        let count = self.maps.len();
        let since = *self.since.get_or_insert(beats);
        if count < 2 || beats.saturating_sub(since) < TURN_BEATS {
            return;
        }
        self.since = Some(beats);
        let x = xorshift(&mut self.seed);
        let step = 1 + usize::try_from(x % (count as u64 - 1)).unwrap_or(0);
        self.at = (self.at + step) % count;
    }

    pub(crate) fn colors(&self, strip: &[Rgb], index: usize) -> Vec<Rgb> {
        let lights = self.maps.get(self.at).and_then(|map| map.lights.get(index));
        lights.map_or_else(Vec::new, |zones| {
            zones
                .iter()
                .map(|at| at.and_then(|at| strip.get(at)).copied().unwrap_or(BLACK))
                .collect()
        })
    }
}
