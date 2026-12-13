//! The effect of a light of one zone: `docs/dreamview.md`, "Music".

use super::super::color::{Rgb, mix};
use super::super::commands::COMMAND_HZ;
use super::{Cx, Fx, QUANTUM_MS, lerp, shade};

const HOLD: usize = 48;
const IDLE_HOLD: usize = 256;
const FADE: f32 = 0.06;
const IDLE_FADE: f32 = 0.015;
const DECAY: f32 = 0.03;
const FLOOR: f32 = 0.55;

#[derive(Default)]
pub(crate) struct Mono {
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

/// The timing of `color` commands: a new color at [`COMMAND_HZ`], and a fade
/// over one period. The fade of the firmware is not measured: one period is a
/// choice.
#[derive(Debug, Default)]
pub(crate) struct Glide {
    span: Option<(Rgb, Rgb)>,
    /// In seconds.
    at: f32,
}

impl Glide {
    /// `now` is the newest color of the effect, `dt` the seconds since the last
    /// call.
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
