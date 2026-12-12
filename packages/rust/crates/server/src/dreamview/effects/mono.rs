//! The effect of a light of one zone, whatever `music.effect` is: a lamp of
//! stacked rings, or a light that takes `color` commands. The effects of a
//! strip move along the zones, and one zone shows them as jumps of color.

use super::super::color::{Rgb, mix};
use super::super::commands::COMMAND_HZ;
use super::{Cx, Fx, QUANTUM_MS, lerp, shade};

/// The steps between two changes of color on beats, before the factor of
/// `sensitivity`: about 0.75 s at speed 50.
const HOLD: usize = 48;
/// The steps between two changes of color with no beat: about 4 s.
const IDLE_HOLD: usize = 256;
/// The share of the way to the new color at each step. 95 % after about 0.75 s.
const FADE: f32 = 0.06;
/// The same in the idle animation: about 3 s.
const IDLE_FADE: f32 = 0.015;
/// The share of the way to the floor at each step, after a beat.
const DECAY: f32 = 0.03;
/// The lowest brightness. The color stays visible between two beats.
const FLOOR: f32 = 0.55;

/// Each beat takes the light toward the next palette color, one change per
/// [`HOLD`] at most, and lifts its brightness to the energy. The color fades,
/// and the brightness falls back to [`FLOOR`]. With no beat, the palette
/// turns slowly.
#[derive(Default)]
pub(crate) struct Mono {
    /// `None` before the first step.
    color: Option<Rgb>,
    index: usize,
    value: f32,
    since: usize,
}

impl Fx for Mono {
    fn step(&mut self, cx: &mut Cx<'_>) -> f32 {
        let look = cx.look;
        let mut color = self.color.unwrap_or_else(|| look.color(0));
        if self.color.is_none() {
            self.value = FLOOR;
        }
        self.since = self.since.saturating_add(1);
        if let Some(energy) = cx.take() {
            self.value = self.value.max(lerp(FLOOR, 1.0, 0.4 + 0.6 * energy));
            if self.since >= look.scaled(HOLD) {
                self.index = (self.index + 1) % look.count();
                self.since = 0;
            }
        } else if cx.idle() && self.since >= IDLE_HOLD {
            self.index = (self.index + 1) % look.count();
            self.since = 0;
        }
        let fade = if cx.idle() { IDLE_FADE } else { FADE };
        color = mix(color, look.color(self.index), fade);
        self.color = Some(color);
        self.value = lerp(self.value, FLOOR, DECAY);
        cx.fill(shade(color, self.value));
        QUANTUM_MS
    }
}

/// A stream of one zone in music mode, timed as a light that takes `color`
/// commands: a new color at [`COMMAND_HZ`], and a fade to it over one
/// period. The fade of the firmware is not measured: one period is a choice.
#[derive(Debug, Default)]
pub(crate) struct Glide {
    /// `None` before the first color.
    span: Option<(Rgb, Rgb)>,
    /// The seconds since the last color.
    at: f32,
}

impl Glide {
    /// The color to show `dt` seconds after the last call, with `now` the
    /// newest color of the effect.
    pub(crate) fn next(&mut self, now: Rgb, dt: f32) -> Rgb {
        #[allow(clippy::cast_possible_truncation)]
        let period = (1.0 / COMMAND_HZ) as f32;
        let Some((from, to)) = self.span.as_mut() else {
            self.span = Some((now, now));
            self.at = 0.0;
            return now;
        };
        self.at += dt;
        if self.at >= period {
            *from = *to;
            *to = now;
            self.at = (self.at - period).min(period);
        }
        mix(*from, *to, (self.at / period).min(1.0))
    }
}
