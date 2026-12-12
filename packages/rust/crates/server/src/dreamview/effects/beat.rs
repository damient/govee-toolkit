//! The effects that change once per beat at most and hold between two
//! beats. A light that takes a new color twice a second follows them: in the
//! room mapping, each zone of the strip is one light.

use super::{Cx, Fx, QUANTUM_MS, lerp, shade};
use crate::dreamview::color::{Rgb, mix};

/// The lowest brightness. A zone that is not on the beat stays visible.
const FLOOR: f32 = 0.12;
/// The share of the way to the floor at each step: about 0.5 s to the floor.
const DECAY: f32 = 0.05;
/// The steps between two moves with no beat: about 1 s.
const IDLE_STEPS: usize = 64;

/// The brightness of a beat of `energy`, from 0.6 to 1.
fn lift(energy: f32) -> f32 {
    lerp(0.6, 1.0, energy)
}

/// The energy of a beat that waits, or of a move of the idle animation.
fn beat_or_idle(cx: &mut Cx<'_>, since: &mut usize) -> Option<f32> {
    *since = since.saturating_add(1);
    if let Some(energy) = cx.take() {
        *since = 0;
        return Some(energy);
    }
    if cx.idle() && *since >= IDLE_STEPS {
        *since = 0;
        return Some(0.3);
    }
    None
}

/// Each beat lights the next zone in the next palette color. The zone that
/// the beat leaves falls to the floor and keeps its color.
#[derive(Debug, Default)]
pub(crate) struct Chase {
    /// `None` before the first beat.
    at: Option<usize>,
    turn: usize,
    colors: Vec<Rgb>,
    values: Vec<f32>,
    since: usize,
}

impl Fx for Chase {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let look = cx.look;
        if self.colors.len() != cx.zones {
            self.colors = (0..cx.zones).map(|zone| look.color(zone)).collect();
            self.values = vec![FLOOR; cx.zones];
            self.at = None;
        }
        if let Some(energy) = beat_or_idle(cx, &mut self.since) {
            let at = self.at.map_or(0, |at| (at + 1) % cx.zones);
            self.turn = (self.turn + 1) % look.count();
            if let (Some(color), Some(value)) = (self.colors.get_mut(at), self.values.get_mut(at)) {
                *color = look.color(self.turn);
                *value = lift(energy);
            }
            self.at = Some(at);
        }
        for (zone, value) in self.values.iter_mut().enumerate() {
            if Some(zone) != self.at {
                *value = lerp(*value, FLOOR, DECAY);
            }
        }
        let frame = self
            .colors
            .iter()
            .zip(&self.values)
            .map(|(c, v)| shade(*c, *v));
        cx.draw(frame.collect::<Vec<_>>());
        QUANTUM_MS
    }
}

/// The two halves of the strip in two palette colors. Each beat swaps them
/// and takes the next pair of colors.
#[derive(Debug, Default)]
pub(crate) struct PingPong {
    side: bool,
    turn: usize,
    value: f32,
    since: usize,
}

impl Fx for PingPong {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let look = cx.look;
        if let Some(energy) = beat_or_idle(cx, &mut self.since) {
            self.side = !self.side;
            self.turn = (self.turn + 1) % look.count();
            self.value = lift(energy);
        }
        self.value = lerp(self.value.max(FLOOR), 0.5, DECAY);
        let (a, b) = (look.color(self.turn), look.color(self.turn + 1));
        let (first, second) = if self.side { (a, b) } else { (b, a) };
        let half = cx.zones.div_ceil(2);
        let frame = (0..cx.zones).map(|zone| {
            let color = if zone < half { first } else { second };
            shade(color, self.value)
        });
        cx.draw(frame.collect::<Vec<_>>());
        QUANTUM_MS
    }
}

/// The palette as a loop along the strip. Each beat turns it one zone on.
#[derive(Debug, Default)]
pub(crate) struct Rotate {
    shift: usize,
    value: f32,
    since: usize,
}

impl Fx for Rotate {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let look = cx.look;
        if let Some(energy) = beat_or_idle(cx, &mut self.since) {
            self.shift = (self.shift + 1) % cx.zones.max(1);
            self.value = lift(energy);
        }
        self.value = lerp(self.value.max(FLOOR), 0.6, DECAY);
        #[allow(clippy::cast_precision_loss)]
        let (count, zones) = (look.count() as f32, cx.zones.max(1) as f32);
        let frame = (0..cx.zones).map(|zone| {
            #[allow(clippy::cast_precision_loss)]
            let at = ((zone + self.shift) % cx.zones.max(1)) as f32 / zones * count;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let low = at.floor() as usize;
            #[allow(clippy::cast_precision_loss)]
            let color = mix(look.color(low), look.color(low + 1), at - low as f32);
            shade(color, self.value)
        });
        cx.draw(frame.collect::<Vec<_>>());
        QUANTUM_MS
    }
}
