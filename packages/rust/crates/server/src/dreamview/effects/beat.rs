//! The effects that change once per beat at most, and hold between beats.

use super::{Cx, Fx, QUANTUM_MS, lerp, shade};
use crate::dreamview::color::{Rgb, mix};

const FLOOR: f32 = 0.12;
const DECAY: f32 = 0.05;
const IDLE_STEPS: usize = 64;

fn lift(energy: f32) -> f32 {
    lerp(0.6, 1.0, energy)
}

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

#[derive(Debug, Default)]
pub(crate) struct Chase {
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
