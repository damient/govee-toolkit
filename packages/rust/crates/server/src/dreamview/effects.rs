//! The music effects: `docs/dreamview.md`, "Music".

use super::color::{BLACK, Rgb, from_bytes, mix, scale};
use super::settings::{Effect, Music};
use super::source::{Analysis, BANDS};

/// The factor on the input: 0.25 at sensitivity 0, 1 at 50, 4 at 100.
pub(crate) fn gain(sensitivity: u8) -> f32 {
    2f32.powf((f32::from(sensitivity) - 50.0) / 25.0)
}

/// What every light of an effect shares.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Look {
    pub(crate) effect: Effect,
    pub(crate) palette: Vec<Rgb>,
    /// [`gain`] of the sensitivity.
    pub(crate) gain: f32,
    /// 0.1 at speed 0, 1 at 50, 1.9 at 100.
    pub(crate) speed: f32,
}

impl Look {
    pub(crate) fn of(music: &Music, palette: &[[u8; 3]]) -> Self {
        let palette: Vec<Rgb> = palette.iter().copied().map(from_bytes).collect();
        Self {
            effect: music.effect,
            palette: if palette.is_empty() {
                vec![[255.0; 3]]
            } else {
                palette
            },
            gain: gain(music.sensitivity),
            speed: 0.1 + f32::from(music.speed) * 0.018,
        }
    }

    /// The palette as a gradient, `t` from 0 to 1.
    fn along(&self, t: f32) -> Rgb {
        let last = self.palette.len() - 1;
        if last == 0 {
            return self.palette.first().copied().unwrap_or(BLACK);
        }
        #[allow(clippy::cast_precision_loss)]
        let at = t.clamp(0.0, 1.0) * last as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let low = (at.floor() as usize).min(last);
        let high = (low + 1).min(last);
        let (a, b) = (self.color(low), self.color(high));
        #[allow(clippy::cast_precision_loss)]
        mix(a, b, at - low as f32)
    }

    /// The palette as a loop, `t` wraps at 1.
    fn around(&self, t: f32) -> Rgb {
        #[allow(clippy::cast_precision_loss)]
        let at = t.rem_euclid(1.0) * self.palette.len() as f32;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let low = at.floor() as usize;
        #[allow(clippy::cast_precision_loss)]
        mix(self.color(low), self.color(low + 1), at - low as f32)
    }

    fn color(&self, index: usize) -> Rgb {
        let count = self.palette.len().max(1);
        self.palette.get(index % count).copied().unwrap_or(BLACK)
    }

    fn input(&self, value: f32) -> f32 {
        (value * self.gain).clamp(0.0, 1.0)
    }
}

/// The state of one light from tick to tick.
#[derive(Debug, Clone, Default)]
pub(crate) struct State {
    /// The onset count of the last tick. `None` before the first tick.
    beats: Option<u64>,
    /// The flash of `pulse`, 1 at an onset, down to 0.
    pulse: f32,
    /// The palette color of `pulse`.
    turn: usize,
    /// The fill of `energy`, 0 to 1.
    fill: f32,
    /// The offset of `wave`, in shares of the light.
    phase: f32,
    /// By zone: the light of `flash`, and its palette color.
    flashes: Vec<(f32, usize)>,
    /// The seed of `flash`.
    seed: u64,
}

impl State {
    pub(crate) fn seeded(seed: u64) -> Self {
        Self {
            seed: seed | 1,
            ..Self::default()
        }
    }

    /// The onsets since the last tick. The first tick counts none.
    fn onsets(&mut self, beats: u64) -> u64 {
        let new = self.beats.map_or(0, |last| beats.saturating_sub(last));
        self.beats = Some(beats);
        new
    }

    /// Xorshift: enough for a choice of zones.
    fn random(&mut self) -> u64 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        x
    }
}

/// The colors of one light of `zones` zones, from 0 to 255. `dt` is the
/// time since the last tick, in seconds.
pub(crate) fn render(
    look: &Look,
    state: &mut State,
    analysis: &Analysis,
    zones: usize,
    dt: f32,
) -> Vec<Rgb> {
    let onsets = state.onsets(analysis.beats);
    if zones == 0 {
        return Vec::new();
    }
    match look.effect {
        Effect::Spectrum => spectrum(look, analysis, zones),
        Effect::Pulse => pulse(look, state, analysis, zones, onsets, dt),
        Effect::Energy => energy(look, state, analysis, zones, dt),
        Effect::Wave => wave(look, state, analysis, zones, dt),
        Effect::Flash => flash(look, state, zones, onsets, dt),
    }
}

#[allow(clippy::cast_precision_loss)]
fn position(zone: usize, zones: usize) -> f32 {
    if zones < 2 {
        0.0
    } else {
        zone as f32 / (zones - 1) as f32
    }
}

/// Low bands at zone 0. A zone takes the mean of its bands, and the palette
/// runs along the light.
fn spectrum(look: &Look, analysis: &Analysis, zones: usize) -> Vec<Rgb> {
    (0..zones)
        .map(|zone| {
            let from = zone * BANDS / zones;
            let to = ((zone + 1) * BANDS / zones).max(from + 1).min(BANDS);
            let bands = analysis.bands.get(from..to).unwrap_or_default();
            #[allow(clippy::cast_precision_loss)]
            let value = bands.iter().sum::<f32>() / bands.len().max(1) as f32;
            scale(look.along(position(zone, zones)), look.input(value))
        })
        .collect()
}

/// The whole light flashes on each onset and fades. The next color of the
/// palette comes with each onset, and the bass keeps a floor.
fn pulse(
    look: &Look,
    state: &mut State,
    analysis: &Analysis,
    zones: usize,
    onsets: u64,
    dt: f32,
) -> Vec<Rgb> {
    if onsets > 0 {
        state.pulse = 1.0;
        state.turn = state.turn.wrapping_add(1);
    } else {
        state.pulse *= (-dt * (2.0 + 6.0 * look.speed)).exp();
    }
    let floor = look.input(analysis.bass) * 0.25;
    let color = scale(look.color(state.turn), state.pulse.max(floor));
    vec![color; zones]
}

/// A meter that fills from zone 0 with the level. It rises at once and
/// falls at the speed.
#[allow(clippy::cast_precision_loss)]
fn energy(look: &Look, state: &mut State, analysis: &Analysis, zones: usize, dt: f32) -> Vec<Rgb> {
    let target = look.input(analysis.level);
    state.fill = if target >= state.fill {
        target
    } else {
        (state.fill - dt * look.speed).max(target)
    };
    let lit = state.fill * zones as f32;
    (0..zones)
        .map(|zone| {
            let share = (lit - zone as f32).clamp(0.0, 1.0);
            scale(look.along(position(zone, zones)), share)
        })
        .collect()
}

/// The palette travels along the light. The level pushes it faster and
/// makes it brighter.
#[allow(clippy::cast_precision_loss)]
fn wave(look: &Look, state: &mut State, analysis: &Analysis, zones: usize, dt: f32) -> Vec<Rgb> {
    let level = look.input(analysis.level);
    state.phase = (state.phase + dt * look.speed * (0.1 + 0.9 * level)).rem_euclid(1.0);
    let light = 0.3 + 0.7 * level;
    (0..zones)
        .map(|zone| {
            let t = zone as f32 / zones as f32 + state.phase;
            scale(look.around(t), light)
        })
        .collect()
}

/// Each onset lights a group of zones at random, in a color of the palette,
/// and the group fades.
fn flash(look: &Look, state: &mut State, zones: usize, onsets: u64, dt: f32) -> Vec<Rgb> {
    state.flashes.resize(zones, (0.0, 0));
    let fade = (-dt * (3.0 + 6.0 * look.speed)).exp();
    for (light, _) in &mut state.flashes {
        *light *= fade;
    }
    if onsets > 0 {
        let group = (zones / 4).max(1);
        let start = usize::try_from(state.random() % zones as u64).unwrap_or(0);
        let color = usize::try_from(state.random() % 8).unwrap_or(0);
        for zone in start..start + group {
            if let Some(slot) = state.flashes.get_mut(zone % zones) {
                *slot = (1.0, color);
            }
        }
    }
    state
        .flashes
        .iter()
        .map(|(light, color)| scale(look.color(*color), *light))
        .collect()
}
