//! The compositing math of `docs/stage.md`, "Render", as pure functions.

use crate::stage::fx::{PaletteState, Rgb, hex};
use crate::stage::scene::{Blend, Fade, PaletteEntry};

/// The opacity of a layer at `t` from its span, its fades and its opacity.
/// `to` is `None` for a layer that lasts to the end.
#[must_use]
pub(crate) fn envelope(from: f64, to: Option<f64>, fade: Fade, opacity: f64, t: f64) -> f64 {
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
pub(crate) fn blend(mode: Blend, a: f32, c: f32, o: f32) -> f32 {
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
pub(crate) fn step(dt: f64, tc: f64) -> f32 {
    if tc <= 0.0 {
        return 1.0;
    }
    #[allow(clippy::cast_possible_truncation)]
    let k = (1.0 - (-dt / tc).exp()) as f32;
    k
}

/// The gain and the low-pass of one light. The attack and the release are
/// time constants in seconds.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tone {
    pub(crate) gain: f32,
    pub(crate) attack: f64,
    pub(crate) release: f64,
}

impl Tone {
    /// Moves `shown` toward `target` over `dt`, adds `spark` past the
    /// low-pass, and writes the bytes. The four slices are the channels of
    /// one light.
    pub(crate) fn settle(
        self,
        dt: f64,
        gamma: f64,
        target: &[f32],
        spark: &[f32],
        shown: &mut [f32],
        bytes: &mut [u8],
    ) {
        let (up, down) = (step(dt, self.attack), step(dt, self.release));
        for (((target, smooth), spark), byte) in target.iter().zip(shown).zip(spark).zip(bytes) {
            let gap = target - *smooth;
            *smooth += gap * if gap > 0.0 { up } else { down };
            let lit = 1.0 - (1.0 - smooth.min(1.0)) * (1.0 - spark.min(1.0));
            *byte = to_byte(lit * self.gain, gamma);
        }
    }
}

/// The times at which a `duck` dims: each span from 0.1 s before its start
/// to `release` after its end, merged, by start. `spans` is by start.
pub(crate) fn duck_windows(spans: &[(f64, f64)], release: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for &(t0, end) in spans {
        let (a, b) = (t0 - 0.1, end + release);
        if a.is_nan() || b.is_nan() || a > b {
            continue;
        }
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// `true` when `t` is inside one of `windows`, from [`duck_windows`].
pub(crate) fn ducked(windows: &[(f64, f64)], t: f64) -> bool {
    let i = windows.partition_point(|w| w.0 <= t);
    i.checked_sub(1)
        .and_then(|i| windows.get(i))
        .is_some_and(|w| t <= w.1)
}

/// Linear 0 to 1 to a device byte: `round(255 * x^(1 / gamma))`, `x`
/// clamped first.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub(crate) fn to_byte(v: f32, gamma: f64) -> u8 {
    let x = f64::from(v.clamp(0.0, 1.0));
    (255.0 * x.powf(1.0 / gamma)).round().clamp(0.0, 255.0) as u8
}

/// A palette timeline, with its stops in linear RGB.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Timeline(Vec<(f64, f64, Vec<Rgb>)>);

impl Timeline {
    /// The timeline of a list of entries, sorted by `from`. A stop that is
    /// not a color reads as black. `Scene::check` refuses one.
    #[must_use]
    pub(crate) fn new(entries: &[PaletteEntry]) -> Self {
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
    pub(crate) fn fixed(stops: &[String]) -> Self {
        Self::new(&[PaletteEntry {
            from: 0.0,
            fade: 0.0,
            stops: stops.to_vec(),
        }])
    }

    /// The palette at `t`: the last entry that started, crossing from the
    /// entry before it over its `fade`.
    #[allow(clippy::cast_possible_truncation)]
    pub(crate) fn state(&self, t: f64, out: &mut PaletteState) {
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

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing)]

    use super::*;
    use crate::stage::scene::{Blend, Fade, PaletteEntry};

    #[test]
    fn envelope_fades_in_and_out() {
        let f = Fade::Pair([0.5, 1.0]);
        assert!((envelope(1.0, Some(2.0), f, 1.0, 0.5)).abs() < 1e-12);
        assert!((envelope(1.0, Some(2.0), f, 1.0, 0.75) - 0.5).abs() < 1e-12);
        assert!((envelope(1.0, Some(2.0), f, 0.8, 1.5) - 0.8).abs() < 1e-12);
        assert!((envelope(1.0, Some(2.0), f, 1.0, 2.25) - 0.75).abs() < 1e-12);
        assert!(envelope(1.0, Some(2.0), f, 1.0, 3.01).abs() < 1e-12);
        assert!((envelope(1.0, None, Fade::Both(0.0), 1.0, 1e6) - 1.0).abs() < 1e-12);
        assert!(envelope(1.0, None, Fade::Both(0.0), 1.0, 0.999).abs() < 1e-12);
    }

    #[test]
    fn blends_follow_their_formulas() {
        let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert!(close(blend(Blend::Screen, 0.5, 0.5, 1.0), 0.75));
        assert!(close(blend(Blend::Screen, 0.5, 2.0, 1.0), 1.0));
        assert!(close(blend(Blend::Add, 0.5, 0.5, 0.5), 0.75));
        assert!(close(blend(Blend::Max, 0.5, 0.8, 0.5), 0.5));
        assert!(close(blend(Blend::Max, 0.3, 0.8, 0.5), 0.4));
        assert!(close(blend(Blend::Over, 0.2, 1.0, 0.25), 0.4));
    }

    #[test]
    fn low_pass_and_bytes() {
        assert!((step(0.07, 0.07) - (1.0 - (-1.0f32).exp())).abs() < 1e-6);
        assert!((step(0.1, 0.0) - 1.0).abs() < 1e-6);
        assert_eq!(to_byte(1.0, 1.3), 255);
        assert_eq!(to_byte(0.0, 1.3), 0);
        assert_eq!(to_byte(-1.0, 1.3), 0);
        assert_eq!(to_byte(2.0, 1.3), 255);
        // round(255 * 0.5^(1 / 1.3)) = 150, as `toByte` of color.mjs.
        assert_eq!(to_byte(0.5, 1.3), 150);
    }

    #[test]
    fn palette_timeline_crosses_over_its_fade() {
        let entry = |from: f64, stops: &str| PaletteEntry {
            from,
            fade: 2.0,
            stops: vec![stops.to_owned()],
        };
        let tl = Timeline::new(&[entry(10.0, "#0000ff"), entry(0.0, "#ff0000")]);
        let mut s = PaletteState::default();
        tl.state(-1.0, &mut s);
        assert_eq!(
            (s.current.clone(), s.previous.len(), s.mix),
            (vec![[1.0, 0.0, 0.0]], 0, 1.0)
        );
        tl.state(11.0, &mut s);
        assert_eq!(s.current, vec![[0.0, 0.0, 1.0]]);
        assert_eq!(s.previous, vec![[1.0, 0.0, 0.0]]);
        assert!((s.mix - 0.5).abs() < 1e-6);
        tl.state(12.5, &mut s);
        assert!(s.previous.is_empty() && (s.mix - 1.0).abs() < 1e-6);
    }

    #[test]
    fn duck_windows_merge_and_hold_their_ends() {
        let w = duck_windows(&[(1.0, 2.0), (2.5, 3.0), (10.0, 11.0)], 1.0);
        assert_eq!(w, [(0.9, 4.0), (9.9, 12.0)]);
        assert!(!ducked(&w, 0.8));
        assert!(ducked(&w, 0.9) && ducked(&w, 4.0) && ducked(&w, 12.0));
        assert!(!ducked(&w, 5.0) && !ducked(&w, 12.1));
        assert!(!ducked(&[], 1.0));
    }
}
