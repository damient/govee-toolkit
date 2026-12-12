//! The effects that move colors along the light.

use std::collections::VecDeque;

use super::{Cx, Fx, ratio, shade};
use crate::dreamview::color::{BLACK, Rgb};

/// Above this zone count, Glide and Ripple start at the center and move to
/// both ends.
pub(crate) const MIRROR_ABOVE: usize = 15;

/// The zones of a light from a line of `half` values that starts at the
/// center: the line backward, then forward, and its last value once more
/// for an odd zone count.
fn mirrored<T: Copy>(line: &[T], zones: usize) -> Vec<T> {
    let half = zones / 2;
    let line = line.get(..half).unwrap_or(line);
    let mut out: Vec<T> = line.iter().rev().chain(line).copied().collect();
    if zones % 2 == 1 {
        out.extend(line.last().copied());
    }
    out
}

/// Each step pushes the current palette color in at the start, and each
/// beat takes the next color. A louder beat makes the steps shorter.
#[derive(Debug, Default)]
pub(crate) struct Glide {
    turn: usize,
    energy: f32,
    line: VecDeque<Option<usize>>,
    /// The quarters of the wait that remain before the next push.
    quarters: u8,
}

impl Fx for Glide {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let period = 15.0 + (50.0 - 50.0 * self.energy).trunc();
        if self.quarters > 0 && cx.beat.is_none() {
            self.quarters -= 1;
            return period / 4.0;
        }
        if let Some(energy) = cx.take() {
            self.turn = (self.turn + 1) % cx.look.count();
            self.energy = energy.clamp(0.1, 0.8);
        }
        self.line.resize(cx.zones, None);
        self.line.push_front(Some(self.turn));
        self.line.truncate(cx.zones);
        let look = cx.look;
        let colors: Vec<Rgb> = self
            .line
            .iter()
            .map(|color| color.map_or(BLACK, |color| look.color(color)))
            .collect();
        if cx.zones > MIRROR_ABOVE {
            cx.draw(mirrored(&colors, cx.zones));
        } else {
            cx.draw(colors);
        }
        self.quarters = 3;
        period / 4.0
    }
}

/// A comet that runs around the light. Each beat moves it 8 zones, makes its
/// tail longer, and moves its colors one palette color on.
#[derive(Debug)]
pub(crate) struct Orbit {
    head: usize,
    target: usize,
    length: usize,
    longest: usize,
    color: usize,
    owed: usize,
    frame: usize,
    grow: bool,
    started: bool,
    wait: f32,
}

impl Orbit {
    pub(crate) fn new(zones: usize) -> Self {
        Self {
            head: 0,
            target: 1,
            length: 1,
            longest: match zones {
                16.. => 9,
                8..=15 => 5,
                4..=7 => 2,
                _ => 1,
            },
            color: 1,
            owed: 0,
            frame: 0,
            grow: false,
            started: false,
            wait: 10.0,
        }
    }
}

impl Fx for Orbit {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let beat = cx.take().is_some();
        if beat {
            (self.frame, self.grow, self.wait) = (0, true, 5.0);
            self.target = (self.target + 1).min(self.longest);
            if self.started {
                self.owed += 10;
            }
        } else {
            self.wait = (self.wait + 1.0).min(15.0);
        }
        if self.grow && self.frame.is_multiple_of(2) {
            self.head = (self.head + 1) % cx.zones;
            if self.length < self.target {
                self.length += 1;
            }
        } else if !self.grow && self.started && self.length > 1 && self.frame.is_multiple_of(3) {
            self.length -= 1;
        }
        self.started |= beat;
        let table = cx.look.table(10);
        if self.owed > 0 {
            self.color = (self.color + 1) % table.len();
            self.owed -= 1;
        }
        self.frame += 1;
        if self.frame > 15 {
            (self.frame, self.grow) = (1, false);
        }
        let first = self.head + 1;
        let (head, length, color) = (self.head, self.length, self.color);
        let zones = cx.zones;
        cx.draw((0..zones).map(|zone| {
            if zone > head || zone + length < first {
                return BLACK;
            }
            let from_start = zone + length - head;
            let index = (color + table.len() * 8 - from_start + 1) % table.len();
            let value = ratio(from_start, length);
            shade(table.get(index).copied().unwrap_or(BLACK), value)
        }));
        self.wait
    }
}

/// Each beat sends a comet from the start, or from the center, in the next
/// palette color. A louder beat makes a longer comet and faster steps.
#[derive(Debug)]
pub(crate) struct Ripple {
    line: VecDeque<Option<(usize, f32)>>,
    turn: usize,
    energy: f32,
    length: usize,
    at: usize,
    quarters: u8,
}

impl Ripple {
    pub(crate) fn new(zones: usize) -> Self {
        Self {
            line: VecDeque::from(vec![None; zones]),
            turn: 0,
            energy: 0.0,
            length: 0,
            at: 0,
            quarters: 0,
        }
    }
}

impl Fx for Ripple {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let period = 5.0 + (5.0 - 5.0 * f64::from(self.energy)).trunc();
        #[allow(clippy::cast_possible_truncation)]
        let quarter = (period / 4.0).floor() as f32;
        if self.quarters > 0 && cx.beat.is_none() {
            self.quarters -= 1;
            return quarter;
        }
        self.quarters = 3;
        if let Some(energy) = cx.take() {
            self.turn = (self.turn + 1) % cx.look.count();
            self.energy = energy.clamp(0.1, 0.9);
            if self.at >= self.length {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let length = (self.energy * 10.0).round() as usize;
                (self.length, self.at) = (length, 1);
            }
        } else if self.length > 0 && self.at <= self.length {
            self.at += 1;
        }
        let lit = self.length > 0 && self.at <= self.length;
        let value = ratio(self.length + 1 - self.at.min(self.length + 1), self.length);
        self.line.push_front(lit.then_some((self.turn, value)));
        self.line.truncate(cx.zones);
        self.line.resize(cx.zones, None);
        let look = cx.look;
        let colors: Vec<Rgb> = self
            .line
            .iter()
            .map(|slot| slot.map_or(BLACK, |(color, value)| shade(look.color(color), value)))
            .collect();
        if cx.zones > MIRROR_ABOVE {
            cx.draw(mirrored(colors.get(1..).unwrap_or_default(), cx.zones));
        } else {
            cx.draw(colors);
        }
        quarter
    }
}
