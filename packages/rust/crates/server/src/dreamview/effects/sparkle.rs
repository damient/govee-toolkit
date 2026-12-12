//! The effects that light random places of the light on each beat.

use super::{Cx, Fx, shade};
use crate::dreamview::color::BLACK;

/// Steps of 10 ms with no beat before the idle animation.
const CALM_STEPS: u32 = 1000;
/// The lowest brightness of a lit group, 0 to 255.
const FLOOR: f32 = 20.0;

/// The zones of one group of Mosaic.
fn group_size(zones: usize) -> usize {
    let first = |sizes: &[usize], or: usize| {
        sizes
            .iter()
            .copied()
            .find(|size| zones.is_multiple_of(*size))
            .unwrap_or(or)
    };
    match zones {
        0..=7 => 1,
        8..=15 => 2,
        16..=21 => 3,
        22..=32 => first(&[4, 5, 6], 4),
        33..=49 => first(&[4, 5, 6, 7], 6),
        50..=99 => first(&[10, 9, 8], 9),
        _ => 10,
    }
}

/// Groups of zones in palette colors that differ from their neighbors. Each
/// beat lights groups to the energy of the beat, and they fade to the floor.
#[derive(Debug)]
pub(crate) struct Mosaic {
    size: usize,
    light: Vec<f32>,
    colors: Vec<usize>,
    goals: Vec<Option<f32>>,
    lit: Vec<usize>,
    energy: f32,
    calm: u32,
    struck: Option<f32>,
}

impl Mosaic {
    pub(crate) fn new(zones: usize) -> Self {
        let size = group_size(zones);
        let count = zones.div_ceil(size).max(1);
        Self {
            size,
            light: vec![FLOOR; count],
            colors: Vec::new(),
            goals: vec![None; count],
            lit: Vec::new(),
            energy: 0.2,
            calm: 0,
            struck: None,
        }
    }

    /// A palette color that differs from the groups beside `group`.
    fn fresh(&self, cx: &mut Cx<'_>, group: usize) -> usize {
        let count = cx.look.count();
        let beside = |at: Option<usize>| at.and_then(|at| self.colors.get(at).copied());
        let (left, right) = (beside(group.checked_sub(1)), beside(Some(group + 1)));
        let mut color = cx.random(count);
        for _ in 0..count {
            if Some(color) != left && Some(color) != right {
                break;
            }
            color = (color + 1) % count;
        }
        color
    }

    fn reset(&mut self, cx: &mut Cx<'_>) {
        let count = self.light.len();
        self.colors.clear();
        for group in 0..count {
            let color = self.fresh(cx, group);
            self.colors.push(color);
        }
        self.light.fill(FLOOR);
        self.goals.fill(None);
        self.lit = cx.shuffled(count).into_iter().take(4.min(count)).collect();
        for group in &self.lit {
            #[allow(clippy::cast_precision_loss)]
            let value = FLOOR + cx.random(230) as f32;
            if let Some(light) = self.light.get_mut(*group) {
                *light = value;
            }
        }
    }

    fn strike(&mut self, cx: &mut Cx<'_>) {
        let goal = (self.energy * 255.0).round();
        let order = cx.shuffled(self.light.len());
        if self.lit.len() < 3 {
            for group in order.into_iter().take(3 - self.lit.len()) {
                if let Some(slot @ None) = self.goals.get_mut(group) {
                    *slot = Some(goal);
                }
            }
        } else {
            for group in order.into_iter().take(2) {
                let low = self.light.get(group).is_some_and(|light| *light < goal);
                if let Some(slot) = self.goals.get_mut(group)
                    && (slot.is_none() || low)
                {
                    *slot = Some(goal);
                }
            }
        }
    }

    fn fade(&mut self, cx: &mut Cx<'_>) {
        for group in 0..self.light.len() {
            let light = self.light.get(group).copied().unwrap_or(FLOOR);
            let goal = self.goals.get(group).copied().flatten();
            let (next, done) = match goal {
                Some(goal) if goal > light => {
                    let next = (light + 52.0).min(255.0);
                    (next, next >= goal)
                }
                Some(goal) => {
                    let next = (light - 5.0).max(FLOOR);
                    (next, next < goal)
                }
                None if (21.0..=26.0).contains(&light) => {
                    let color = self.fresh(cx, group);
                    if let Some(slot) = self.colors.get_mut(group) {
                        *slot = color;
                    }
                    self.lit.retain(|lit| *lit != group);
                    (FLOOR, false)
                }
                None => ((light - 5.0).max(FLOOR), false),
            };
            if let Some(slot) = self.light.get_mut(group) {
                *slot = next;
            }
            if done && let Some(slot) = self.goals.get_mut(group) {
                *slot = None;
            }
        }
    }

    /// Groups in the list rise to 45 and leave it, the others fall below the
    /// floor and join it.
    fn breathe(&mut self) {
        for (group, light) in self.light.iter_mut().enumerate() {
            if self.lit.contains(&group) {
                if *light >= 45.0 {
                    self.lit.retain(|lit| *lit != group);
                }
                *light += 1.0;
            } else {
                if *light < FLOOR {
                    self.lit.push(group);
                }
                *light -= 1.0;
            }
        }
    }
}

impl Fx for Mosaic {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        if self.colors.is_empty() {
            self.reset(cx);
        }
        self.calm = (self.calm + 1).min(CALM_STEPS + 100);
        if let Some(energy) = cx.take() {
            self.energy = energy.max(0.2);
            if self.calm > CALM_STEPS {
                self.reset(cx);
            }
            self.calm = 0;
            if self.struck.is_none_or(|at| cx.clock - at >= 0.04) {
                self.struck = Some(cx.clock);
                self.strike(cx);
            }
        }
        if self.calm < CALM_STEPS {
            self.fade(cx);
        } else {
            self.breathe();
        }
        let look = cx.look;
        let zones = cx.zones;
        cx.draw((0..zones).map(|zone| {
            let group = zone / self.size;
            let color = look.color(self.colors.get(group).copied().unwrap_or(0));
            shade(
                color,
                self.light.get(group).copied().unwrap_or(FLOOR) / 255.0,
            )
        }));
        10.0
    }
}

/// A lit zone of Sparks: its color, its brightness from 0 to 255, and
/// whether it rises.
#[derive(Debug, Clone, Copy)]
struct Spot {
    color: usize,
    light: f32,
    rising: bool,
}

/// Each beat lights a blob at a random free place, in the next palette
/// color. The center flashes, and the light spreads to the sides.
#[derive(Debug)]
pub(crate) struct Sparks {
    /// The brightness of the blob, from its center out, 0 to 255.
    shape: &'static [f32],
    /// The change of the brightness per step.
    pace: f32,
    /// Above this start value, a zone falls at once.
    falls_from: f32,
    spots: Vec<Option<Spot>>,
    turn: usize,
    calm: u32,
    breath: Vec<(f32, bool)>,
}

impl Sparks {
    pub(crate) fn new(zones: usize) -> Self {
        let (shape, pace, falls_from): (&'static [f32], f32, f32) = match zones {
            21.. => (&[255.0, 125.0, 30.0], 20.0, 240.0),
            11..=20 => (&[255.0, 125.0], 15.0, 200.0),
            _ => (&[70.0], 10.0, 240.0),
        };
        Self {
            shape,
            pace,
            falls_from,
            spots: vec![None; zones],
            turn: 0,
            calm: 0,
            breath: Vec::new(),
        }
    }

    fn spawn(&mut self, cx: &mut Cx<'_>) {
        let reach = self.shape.len() - 1;
        let zones = self.spots.len();
        let free = |spots: &[Option<Spot>], center: usize| {
            let (from, to) = (
                center.saturating_sub(reach + 1),
                (center + reach + 1).min(zones - 1),
            );
            spots
                .get(from..=to)
                .is_some_and(|zones| zones.iter().all(Option::is_none))
        };
        let Some(center) = cx
            .shuffled(zones)
            .into_iter()
            .find(|&center| center >= reach && center + reach < zones && free(&self.spots, center))
        else {
            return;
        };
        for (distance, light) in self.shape.iter().enumerate() {
            let spot = Spot {
                color: self.turn,
                light: *light,
                rising: *light < self.falls_from,
            };
            for zone in [center - distance, center + distance] {
                if let Some(slot) = self.spots.get_mut(zone) {
                    *slot = Some(spot);
                }
            }
        }
        self.turn = (self.turn + 1) % cx.look.count();
    }
}

impl Fx for Sparks {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        self.calm = (self.calm + 1).min(CALM_STEPS + 100);
        if cx.take().is_some() {
            self.calm = 0;
            self.breath.clear();
            self.spawn(cx);
        }
        let look = cx.look;
        let zones = cx.zones;
        if self.calm >= CALM_STEPS {
            if self.breath.is_empty() {
                self.spots.fill(None);
                self.breath = vec![(FLOOR, true); 5.min(zones)];
            }
            for (light, rising) in &mut self.breath {
                *light += if *rising { 1.0 } else { -1.0 };
                if *light > 46.0 || *light <= 21.0 {
                    *rising = *light <= 21.0;
                }
            }
            let breath = &self.breath;
            cx.draw((0..zones).map(|zone| {
                breath
                    .get(zone)
                    .map_or(BLACK, |(light, _)| shade([255.0; 3], light / 255.0))
            }));
            return 10.0;
        }
        for slot in &mut self.spots {
            if let Some(spot) = slot {
                if spot.rising {
                    spot.light = (spot.light + self.pace).min(255.0);
                    spot.rising = spot.light < 255.0;
                } else {
                    spot.light -= self.pace;
                    if spot.light < 30.0 {
                        *slot = None;
                    }
                }
            }
        }
        let spots = &self.spots;
        cx.draw(spots.iter().map(|slot| {
            slot.map_or(BLACK, |spot| {
                shade(look.color(spot.color), spot.light / 255.0)
            })
        }));
        10.0
    }
}
