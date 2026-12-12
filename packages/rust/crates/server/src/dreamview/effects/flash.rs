//! The effects that flash the light or groups of zones on each beat.

use super::{Cx, Fx, lerp, ratio, shade};
use crate::dreamview::color::{BLACK, Rgb};

/// `base * (1 - energy)` steps, 1 at least.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn by_energy(base: f32, energy: f32) -> usize {
    ((base * (1.0 - energy)).floor() as usize).max(1)
}

/// Contiguous groups of zones. Up to 10 zones, one zone per group. Above, an
/// even count of groups near the square root of the zone count.
pub(super) fn groups(zones: usize) -> Vec<Vec<usize>> {
    if zones <= 10 {
        return (0..zones.max(1)).map(|zone| vec![zone]).collect();
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let mut count = (zones as f64).sqrt().round() as usize;
    if count % 2 == 1 {
        let (below, above) = (count - 1, count + 1);
        count = if below > 0 && zones % below <= zones % above {
            below
        } else {
            above
        };
    }
    let (size, extra) = (zones / count, zones % count);
    let mut start = 0;
    (0..count)
        .map(|group| {
            let len = size + usize::from(group < extra);
            let zones = (start..start + len).collect();
            start += len;
            zones
        })
        .collect()
}

fn paint(cx: &mut Cx<'_>, groups: &[Vec<usize>], color: impl Fn(usize) -> Rgb) {
    let mut frame = vec![BLACK; cx.zones];
    for (index, group) in groups.iter().enumerate() {
        for zone in group {
            if let Some(slot) = frame.get_mut(*zone) {
                *slot = color(index);
            }
        }
    }
    cx.draw(frame);
}

/// The whole light rises to full in the next palette color, then falls to
/// 10%. A beat during the fall starts the next rise from where it is.
#[derive(Debug, Default)]
pub(crate) struct Pulse {
    turn: usize,
    color: Rgb,
    value: f32,
    /// The step, its count, and the value at the start of the rise.
    rise: Option<(usize, usize, f32)>,
    fall: Option<(usize, usize)>,
}

impl Fx for Pulse {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        if let Some((step, steps, from)) = self.rise {
            self.value = lerp(from, 1.0, ratio(step + 1, steps));
            cx.fill(shade(self.color, self.value));
            self.rise = (step + 1 < steps).then_some((step + 1, steps, from));
            if self.rise.is_none() {
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let down = ((steps as f32 * 1.5) as usize).max(1);
                self.fall = Some((0, down));
            }
            return 1.0;
        }
        if let Some(energy) = cx.take() {
            let steps = cx.look.scaled(by_energy(15.0, energy));
            self.color = cx.look.color(self.turn);
            self.turn = (self.turn + 1) % cx.look.count();
            self.rise = Some((0, steps, self.value));
            self.fall = None;
            return self.step(cx);
        }
        if let Some((step, steps)) = self.fall {
            self.value = lerp(1.0, 0.1, ratio(step + 1, steps));
            cx.fill(shade(self.color, self.value));
            self.fall = (step + 1 < steps).then_some((step + 1, steps));
            return 1.0;
        }
        if cx.idle() {
            cx.fill(shade(cx.look.color(self.turn), 0.1));
            return 500.0;
        }
        10.0
    }
}

/// On each beat, a random set of groups in one half of the light rises and
/// falls in the next palette color. A loud beat lights the whole light.
#[derive(Debug)]
pub(crate) struct Flash {
    groups: Vec<Vec<usize>>,
    turn: usize,
    color: Rgb,
    full: bool,
    picked: Vec<usize>,
    rise: Option<(usize, usize)>,
    hold: bool,
    fall: Option<(usize, usize)>,
    /// The idle animation: the step from 0 to 101.
    idle: usize,
}

impl Flash {
    pub(crate) fn new(zones: usize) -> Self {
        Self {
            groups: groups(zones),
            turn: 0,
            color: BLACK,
            full: false,
            picked: Vec::new(),
            rise: None,
            hold: false,
            fall: None,
            idle: 0,
        }
    }

    fn frame(&self, cx: &mut Cx<'_>, value: f32) {
        let (color, full) = (self.color, self.full);
        let lit = shade(color, value);
        paint(cx, &self.groups, |group| {
            if full {
                color
            } else if self.picked.contains(&group) {
                lit
            } else {
                BLACK
            }
        });
    }

    fn pick(&mut self, cx: &mut Cx<'_>) {
        let count = self.groups.len();
        let half = count / 2;
        let picks = if half > 2 { half / 2 } else { 1 };
        let second = cx.random(2) == 1;
        self.picked.clear();
        for _ in 0..picks {
            let group = if second {
                half + cx.random(count - half)
            } else {
                cx.random(half)
            };
            if !self.picked.contains(&group) {
                self.picked.push(group);
            }
        }
    }
}

impl Fx for Flash {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        if let Some((step, steps)) = self.rise {
            self.frame(cx, lerp(0.1, 1.0, ratio(step + 1, steps)));
            self.rise = (step + 1 < steps).then_some((step + 1, steps));
            if self.rise.is_none() {
                self.hold = self.full;
                let down = if self.full { 15 } else { steps };
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let down = ((down as f32 * 1.5) as usize).max(1);
                self.fall = Some((0, down));
            }
            return 5.0;
        }
        if self.hold {
            self.hold = false;
            return 100.0;
        }
        if let Some((mut step, steps)) = self.fall {
            // A beat that waits makes the fall skip every other step.
            if cx.beat.is_some() && step.is_multiple_of(2) {
                step = (step + 1).min(steps);
            }
            self.frame(cx, lerp(1.0, 0.1, ratio((step + 1).min(steps), steps)));
            self.fall = (step + 1 < steps).then_some((step + 1, steps));
            return 5.0;
        }
        if let Some(energy) = cx.take() {
            self.idle = 0;
            self.color = cx.look.color(self.turn);
            self.turn = (self.turn + 1) % cx.look.count();
            self.full = energy >= 0.8;
            self.pick(cx);
            self.rise = Some((0, cx.look.scaled(by_energy(10.0, energy))));
            return self.step(cx);
        }
        if cx.idle() {
            // The last group breathes from 10% to full and back.
            let value = if self.idle <= 50 {
                lerp(0.1, 1.0, ratio(self.idle, 50))
            } else {
                lerp(1.0, 0.1, ratio(self.idle - 51, 50))
            };
            let color = shade(cx.look.color(self.turn), value);
            let last = self.groups.len().saturating_sub(1);
            paint(
                cx,
                &self.groups,
                |group| if group == last { color } else { BLACK },
            );
            self.idle = (self.idle + 1) % 102;
            return 10.0;
        }
        10.0
    }
}

/// Each group holds a palette color. On each beat, a third of the groups
/// dips to 10% and comes back, faster on a loud beat.
#[derive(Debug)]
pub(crate) struct Keys {
    groups: Vec<Vec<usize>>,
    colors: Vec<usize>,
    /// The clock of the last choice of colors.
    painted: Option<f32>,
    /// The clock of the last beat.
    struck: Option<f32>,
    picked: Vec<usize>,
    /// The step of the dip, from 0 to `2 * (steps + 1)`, and the step count.
    dip: Option<(usize, usize)>,
}

impl Keys {
    pub(crate) fn new(zones: usize) -> Self {
        Self {
            groups: groups(zones),
            colors: Vec::new(),
            painted: None,
            struck: None,
            picked: Vec::new(),
            dip: None,
        }
    }

    fn frame(&self, cx: &mut Cx<'_>, value: f32) {
        let look = cx.look;
        let color = |group: usize| look.color(self.colors.get(group).copied().unwrap_or(0));
        paint(cx, &self.groups, |group| {
            if self.picked.contains(&group) {
                shade(color(group), value)
            } else {
                color(group)
            }
        });
    }

    fn paint(&mut self, cx: &mut Cx<'_>) {
        let count = cx.look.count();
        self.colors = (0..self.groups.len()).map(|_| cx.random(count)).collect();
        self.painted = Some(cx.clock);
        self.picked.clear();
        self.frame(cx, 1.0);
    }
}

impl Fx for Keys {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        if let Some((step, steps)) = self.dip {
            let value = if step <= steps {
                1.0 - 0.9 * ratio(step, steps)
            } else {
                0.1 + 0.9 * ratio(step - steps - 1, steps)
            };
            self.frame(cx, value);
            self.dip = (step + 1 < 2 * (steps + 1)).then_some((step + 1, steps));
            return 1.0;
        }
        if let Some(energy) = cx.take() {
            if self.painted.is_none_or(|at| cx.clock - at > 5.0) {
                self.paint(cx);
            }
            if self.struck.is_none_or(|at| cx.clock - at > 0.35) {
                let count = self.groups.len();
                let picks = if count <= 3 { 1 } else { count.div_ceil(3) };
                self.picked.clear();
                for _ in 0..picks {
                    let group = cx.random(count);
                    if !self.picked.contains(&group) {
                        self.picked.push(group);
                    }
                }
            }
            self.struck = Some(cx.clock);
            self.dip = Some((0, cx.look.scaled(by_energy(15.0, energy))));
            return self.step(cx);
        }
        if cx.idle() {
            if self.colors.is_empty() {
                self.paint(cx);
            }
            self.picked.clear();
            self.frame(cx, 1.0);
            return 500.0;
        }
        10.0
    }
}
