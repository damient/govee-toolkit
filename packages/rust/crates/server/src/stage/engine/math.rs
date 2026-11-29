//! The compositing math of `docs/stage.md`, "Render", as pure functions.

use govee_toolkit_stage_fx::abi::PaletteState;
use govee_toolkit_stage_fx::{Rgb, hex};

use crate::stage::scene::{Blend, Fade, PaletteEntry};

/// The opacity of a layer at `t` from its span, its fades and its opacity.
/// `to` is `None` for a layer that lasts to the end.
#[must_use]
pub fn envelope(from: f64, to: Option<f64>, fade: Fade, opacity: f64, t: f64) -> f64 {
    let (fade_in, fade_out) = fade.pair();
    let to = to.unwrap_or(f64::INFINITY);
    if t < from - fade_in || t > to + fade_out {
        return 0.0;
    }
    let a = if fade_in > 0.0 {
        ((t - from + fade_in) / fade_in).min(1.0)
    } else {
        f64::from(u8::from(t >= from))
    };
    let b = if fade_out > 0.0 {
        ((to + fade_out - t) / fade_out).min(1.0)
    } else {
        f64::from(u8::from(t <= to))
    };
    a.min(b).max(0.0) * opacity
}

/// One channel of a color `c` at opacity `o` into the buffer value `a`.
#[must_use]
pub fn blend(mode: Blend, a: f32, c: f32, o: f32) -> f32 {
    let b = c * o;
    match mode {
        Blend::Add => a + b,
        Blend::Max => a.max(b),
        Blend::Over => a + (c - a) * o,
        Blend::Screen => 1.0 - (1.0 - a) * (1.0 - b.min(1.0)),
    }
}

/// The share of the gap that the low-pass closes in `dt`, for a time
/// constant `tc`: `1 - exp(-dt / tc)`. A constant of 0 closes it at once.
#[must_use]
pub fn step(dt: f64, tc: f64) -> f32 {
    if tc <= 0.0 {
        return 1.0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let k = (1.0 - (-dt / tc).exp()) as f32;
    k
}

/// Linear 0 to 1 to a device byte: `round(255 * x^(1 / gamma))`, `x`
/// clamped first.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn to_byte(v: f32, gamma: f64) -> u8 {
    let x = f64::from(v.clamp(0.0, 1.0));
    (255.0 * x.powf(1.0 / gamma)).round().clamp(0.0, 255.0) as u8
}

/// A palette timeline, with its stops in linear RGB.
#[derive(Debug, Clone, PartialEq)]
pub struct Timeline(Vec<(f64, f64, Vec<Rgb>)>);

impl Timeline {
    /// The timeline of a list of entries, sorted by `from`. A stop that is
    /// not a color reads as black. `Scene::check` refuses one.
    #[must_use]
    pub fn new(entries: &[PaletteEntry]) -> Self {
        let mut list: Vec<(f64, f64, Vec<Rgb>)> = entries
            .iter()
            .map(|p| {
                (
                    p.from,
                    p.fade,
                    p.stops.iter().map(|s| hex(s).unwrap_or_default()).collect(),
                )
            })
            .collect();
        list.sort_by(|a, b| a.0.total_cmp(&b.0));
        Self(list)
    }

    /// A timeline of one palette.
    #[must_use]
    pub fn fixed(stops: &[String]) -> Self {
        Self::new(&[PaletteEntry {
            from: 0.0,
            fade: 0.0,
            stops: stops.to_vec(),
        }])
    }

    /// The palette at `t`: the last entry that started, crossing from the
    /// entry before it over its `fade`.
    #[allow(clippy::cast_possible_truncation)]
    pub fn state(&self, t: f64, out: &mut PaletteState) {
        let i = self.0.iter().rposition(|e| e.0 <= t).unwrap_or(0);
        let Some((from, fade, stops)) = self.0.get(i) else {
            *out = PaletteState {
                mix: 1.0,
                ..PaletteState::default()
            };
            return;
        };
        let k = match i.checked_sub(1).and_then(|j| self.0.get(j)) {
            Some(_) if *fade > 0.0 => ((t - from) / fade).clamp(0.0, 1.0),
            _ => 1.0,
        };
        out.current.clone_from(stops);
        out.previous.clear();
        if k < 1.0
            && let Some(prev) = i.checked_sub(1).and_then(|j| self.0.get(j))
        {
            out.previous.clone_from(&prev.2);
        }
        out.mix = k as f32;
    }
}
