//! The effects that fill the light from one end or from the center.

use super::{Cx, Fx, lerp, ratio, shade};
use crate::dreamview::color::{BLACK, Rgb};

/// A meter: on each beat it fills to `zones * energy` along the palette,
/// then falls. A louder beat fills faster.
#[derive(Debug, Default)]
pub(crate) struct Level {
    /// The last zone that the meter lights.
    top: usize,
    /// The step, the step count and the last zone to reach.
    rise: Option<(usize, usize, usize)>,
    /// The step down to 1, the step count and the highest zone.
    fall: Option<(usize, usize, usize)>,
    turn: usize,
    /// The idle animation: the step from 0 to 101.
    idle: Option<usize>,
}

impl Level {
    fn meter(cx: &mut Cx<'_>, last: usize) {
        let colors = cx.look.gradient(last + 1);
        let zones = cx.zones;
        cx.draw((0..zones).map(|zone| colors.get(zone).copied().unwrap_or(BLACK)));
    }
}

impl Fx for Level {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        if let Some((mut step, steps, target)) = self.rise {
            while step <= steps {
                #[allow(
                    clippy::cast_precision_loss,
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss
                )]
                let zone = (cx.zones as f32 * ratio(step, steps)).floor() as usize;
                step += 1;
                if (self.top..=target).contains(&zone) {
                    Self::meter(cx, zone);
                    self.rise = Some((step, steps, target));
                    return 10.0;
                }
            }
            self.rise = None;
            self.fall = Some((steps, steps, target));
        }
        if let Some((step, steps, high)) = self.fall {
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let zone = (high as f32 * ratio(step, steps)).floor() as usize;
            self.top = zone;
            Self::meter(cx, zone);
            self.fall = (step > 1 && cx.beat.is_none()).then_some((step - 1, steps, high));
            return 30.0;
        }
        if let Some(energy) = cx.take() {
            self.idle = None;
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let target = ((cx.zones as f32 * energy).floor() as usize).max(self.top);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let base = ((100.0 * (1.0 - energy)) as usize).max(1);
            self.rise = Some((0, cx.look.scaled(base), target.min(cx.zones - 1)));
            return self.step(cx);
        }
        if cx.idle() {
            // The first fifth of the light breathes in the next palette color.
            let step = if let Some(step) = self.idle {
                step
            } else {
                self.turn = (self.turn + 1) % cx.look.count();
                0
            };
            let value = if step <= 50 {
                lerp(0.1, 1.0, ratio(step, 50))
            } else {
                lerp(1.0, 0.1, ratio(step - 51, 50))
            };
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let last = ((cx.zones as f32 * 0.2) as usize).max(1);
            let color = shade(cx.look.color(self.turn), value);
            let zones = cx.zones;
            cx.draw((0..zones).map(|zone| if zone <= last { color } else { BLACK }));
            self.idle = (step < 101).then_some(step + 1);
            return 10.0;
        }
        10.0
    }
}

/// The light in 1 to 4 groups. On each beat, one group in turn sweeps in a
/// random palette color, and the groups that swept before keep a glow.
#[derive(Debug)]
pub(crate) struct Sweep {
    groups: Vec<std::ops::Range<usize>>,
    /// 2 for the group that swept last, 1 for the one before, then 0.
    glow: Vec<u8>,
    colors: Vec<usize>,
    deck: Vec<usize>,
    current: usize,
    /// The step of the sweep, from 0 to the size of the smallest group.
    step_at: Option<usize>,
    hurry: bool,
    /// The ms that a hurried sweep takes off each wait.
    shorter: f32,
}

impl Sweep {
    pub(crate) fn new(zones: usize) -> Self {
        let count = match zones {
            0..=15 => 1,
            16..=30 => 2,
            31..=45 => 3,
            _ => 4,
        };
        let size = zones / count;
        let groups = (0..count)
            .map(|group| {
                let end = if group + 1 == count {
                    zones
                } else {
                    (group + 1) * size
                };
                group * size..end
            })
            .collect();
        Self {
            groups,
            glow: vec![0; count],
            colors: (0..count).collect(),
            deck: Vec::new(),
            current: 0,
            step_at: None,
            hurry: false,
            shorter: 0.0,
        }
    }

    fn frame(&self, cx: &mut Cx<'_>, step: usize) {
        let look = cx.look;
        let mut frame = vec![BLACK; cx.zones];
        for (group, range) in self.groups.iter().enumerate() {
            let color = look.color(self.colors.get(group).copied().unwrap_or(0));
            let size = range.len();
            for (at, zone) in range.clone().enumerate() {
                let value = if group == self.current {
                    if step.is_multiple_of(2) {
                        (at <= step).then(|| 1.0 - 0.9 * ratio(step - at, size))
                    } else if at >= step {
                        Some(0.1 + 0.9 * ratio(at - step, size))
                    } else {
                        Some(0.1)
                    }
                } else {
                    match self.glow.get(group) {
                        Some(2) => Some(0.05),
                        Some(1) => Some(0.02),
                        _ => None,
                    }
                };
                if let (Some(slot), Some(value)) = (frame.get_mut(zone), value) {
                    *slot = shade(color, value);
                }
            }
        }
        cx.draw(frame);
    }
}

impl Fx for Sweep {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let smallest = self
            .groups
            .iter()
            .map(ExactSizeIterator::len)
            .min()
            .unwrap_or(0);
        if let Some(step) = self.step_at {
            // The sweep in takes the even steps, the sweep out the odd steps.
            if step.is_multiple_of(2) && cx.beat.is_some() {
                self.hurry = true;
            }
            if self.hurry {
                self.shorter = (self.shorter + 5.0).min(60.0);
            }
            self.frame(cx, step);
            let next = if step.is_multiple_of(2) && step + 2 >= smallest {
                1
            } else {
                step + 2
            };
            self.step_at = (next < smallest).then_some(next);
            if self.step_at.is_none() {
                for (group, glow) in self.glow.iter_mut().enumerate() {
                    if group != self.current {
                        *glow = glow.saturating_sub(1);
                    }
                }
            }
            return 60.0 - self.shorter;
        }
        if cx.take().is_some() {
            if self.deck.is_empty() {
                self.deck = cx.shuffled(self.groups.len());
            }
            self.current = self.deck.pop().unwrap_or(0);
            if let Some(glow) = self.glow.get_mut(self.current) {
                *glow = 2;
            }
            let color = cx.random(cx.look.count());
            if let Some(slot) = self.colors.get_mut(self.current) {
                *slot = color;
            }
            (self.hurry, self.shorter) = (false, 0.0);
            self.step_at = (smallest > 0).then_some(0);
            return self.step(cx);
        }
        if cx.idle() {
            cx.fill(BLACK);
            return 500.0;
        }
        10.0
    }
}

/// From the center, a main color grows over a background color that peaks
/// at the center. Each beat shrinks the main color and grows the next one.
#[derive(Debug, Default)]
pub(crate) struct Bloom {
    /// How far the main color reaches, 0 to 1.
    reach: f32,
    turn: usize,
    main: Rgb,
    back: Rgb,
    cut: bool,
    /// The steps that remain: down to 0, then up to the count.
    shrink: Option<(usize, usize)>,
    grow: Option<(usize, usize)>,
    /// Whether the animation runs with no beat.
    calm: bool,
}

impl Bloom {
    fn frame(&self, cx: &mut Cx<'_>) {
        let center = cx.zones / 2;
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let radius = (center as f32 * self.reach).floor() as usize;
        let side = center.saturating_sub(1);
        let zones = cx.zones;
        cx.draw((0..zones).map(|zone| {
            let distance = zone.abs_diff(center);
            if distance <= radius {
                let value = if distance == 0 {
                    1.0
                } else if distance == radius {
                    0.1
                } else {
                    1.0 - 0.9 * ratio(distance, radius)
                };
                return shade(self.main, value);
            }
            let value = if side == 0 {
                1.0
            } else if zone >= center {
                1.0 - 0.9 * ratio(zone - center, side)
            } else {
                0.1 + 0.9 * ratio(zone, side)
            };
            shade(self.back, value.max(0.1))
        }));
    }

    fn next(&mut self, cx: &Cx<'_>) -> Rgb {
        let color = cx.look.color(self.turn);
        self.turn = (self.turn + 1) % cx.look.count();
        color
    }
}

impl Fx for Bloom {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let wait = if self.calm { 50.0 } else { 20.0 };
        if let Some((step, steps)) = self.shrink {
            if self.calm && cx.beat.is_some() {
                (self.shrink, self.cut, self.calm) = (None, true, false);
                return self.step(cx);
            }
            self.reach = ratio(step, steps);
            self.frame(cx);
            self.shrink = step.checked_sub(1).map(|step| (step, steps));
            if self.shrink.is_none() {
                self.main = self.next(cx);
                self.grow = Some((0, steps));
            }
            return wait;
        }
        if let Some((step, steps)) = self.grow {
            self.reach = ratio(step, steps);
            self.frame(cx);
            if cx.beat.is_some() {
                (self.grow, self.cut, self.calm) = (None, true, false);
                return self.step(cx);
            }
            self.grow = (step < steps).then_some((step + 1, steps));
            return if self.calm { 50.0 } else { 1.0 };
        }
        if cx.take().is_some() {
            self.calm = false;
            if !self.cut {
                self.back = self.next(cx);
            }
            self.cut = false;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let from = (self.reach * 20.0).round() as usize;
            self.shrink = Some((from, 20));
            return self.step(cx);
        }
        if cx.idle() {
            self.calm = true;
            self.back = self.next(cx);
            self.shrink = Some((30, 30));
            return self.step(cx);
        }
        10.0
    }
}
