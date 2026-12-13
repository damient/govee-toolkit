//! The music effects: `docs/dreamview.md`, "Music".
//!
//! Each effect is a machine of steps. A step draws a frame and gives the
//! wait before the next step, so that the effects keep their timing at any
//! rate of the engine.

mod beat;
mod bounce;
mod flash;
mod meter;
mod mono;
mod sparkle;
mod travel;

pub(crate) use mono::Glide;
pub(crate) use travel::MIRROR_ABOVE;

use super::color::{BLACK, Rgb, from_bytes, mix, scale};
use super::settings::{Effect, Music};
use super::source::Analysis;

/// The factor on the input: 0.25 at sensitivity 0, 1 at 50, 4 at 100.
pub(crate) fn gain(sensitivity: u8) -> f32 {
    2f32.powf((f32::from(sensitivity) - 50.0) / 25.0)
}

/// The waits of the effects are multiples of this, in ms.
const QUANTUM_MS: f32 = 1000.0 / 64.0;
/// The most steps of one tick, so that a short wait cannot hold the engine.
const MOST_STEPS: usize = 64;
/// The time with no beat after which an effect shows its idle animation.
pub(super) const IDLE_S: f32 = 2.0;

/// What every light of an effect shares.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Look {
    pub(crate) effect: Effect,
    pub(crate) palette: Vec<Rgb>,
    /// The factor on the step count of an animation: 2 at sensitivity 0, 1
    /// at 50, 0.5 at 100. A higher sensitivity answers faster.
    pub(crate) steps: f32,
    /// The factor on each wait: 2 at speed 0, 1 at 50, 0.5 at 100.
    pub(crate) pace: f32,
}

impl Look {
    pub(crate) fn of(music: &Music, palette: &[[u8; 3]]) -> Self {
        let palette: Vec<Rgb> = palette.iter().copied().map(from_bytes).collect();
        let sensitivity = f32::from(music.sensitivity);
        Self {
            effect: music.effect,
            palette: if palette.is_empty() {
                vec![[255.0; 3]]
            } else {
                palette
            },
            steps: if sensitivity > 50.0 {
                1.0 - (sensitivity - 51.0) / 49.0 * 0.5
            } else {
                2.0 - (sensitivity - 1.0) / 49.0
            },
            pace: 2f32.powf((50.0 - f32::from(music.speed)) / 50.0),
        }
    }

    pub(super) fn color(&self, index: usize) -> Rgb {
        let count = self.palette.len().max(1);
        self.palette.get(index % count).copied().unwrap_or(BLACK)
    }

    pub(super) fn count(&self) -> usize {
        self.palette.len().max(1)
    }

    /// The color at `turn`, then `turn` moves to the next color.
    pub(super) fn next(&self, turn: &mut usize) -> Rgb {
        let color = self.color(*turn);
        *turn = (*turn + 1) % self.count();
        color
    }

    /// `base` step count times [`Self::steps`], 1 at least.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub(super) fn scaled(&self, base: usize) -> usize {
        #[allow(clippy::cast_precision_loss)]
        let steps = (base as f32 * self.steps).round() as usize;
        steps.max(1)
    }

    /// `count` colors along the palette. Fewer colors than the palette take
    /// its first and last color only.
    pub(super) fn gradient(&self, count: usize) -> Vec<Rgb> {
        let last = self.count() - 1;
        (0..count)
            .map(|index| {
                #[allow(clippy::cast_precision_loss)]
                let t = if count < 2 {
                    0.0
                } else {
                    index as f32 / (count - 1) as f32
                };
                if count <= last {
                    return mix(self.color(0), self.color(last), t);
                }
                #[allow(clippy::cast_precision_loss)]
                let at = t * last as f32;
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let low = (at.floor() as usize).min(last);
                #[allow(clippy::cast_precision_loss)]
                mix(self.color(low), self.color(low + 1), at - low as f32)
            })
            .collect()
    }

    /// `per` colors from each palette color to the next, around the palette.
    pub(super) fn table(&self, per: usize) -> Vec<Rgb> {
        let per = per.max(1);
        (0..self.count() * per)
            .map(|index| {
                let (color, k) = (index / per, index % per);
                #[allow(clippy::cast_precision_loss)]
                let t = if per < 2 {
                    0.0
                } else {
                    k as f32 / (per - 1) as f32
                };
                mix(self.color(color), self.color(color + 1), t)
            })
            .collect()
    }
}

/// `color` with its HSV value set to `value`, from 0 to 1. Hue and
/// saturation stay, and black stays black.
pub(super) fn shade(color: Rgb, value: f32) -> Rgb {
    let top = color.iter().copied().fold(0.0, f32::max);
    if top <= 0.0 {
        return BLACK;
    }
    scale(color, value.clamp(0.0, 1.0) * 255.0 / top)
}

/// `a` to `b` by `t`.
pub(super) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `part / whole` as `f32`, 0 when `whole` is 0.
#[allow(clippy::cast_precision_loss)]
pub(super) fn ratio(part: usize, whole: usize) -> f32 {
    if whole == 0 {
        0.0
    } else {
        part as f32 / whole as f32
    }
}

/// What a step reads and writes.
pub(super) struct Cx<'a> {
    pub(super) look: &'a Look,
    pub(super) zones: usize,
    /// The energy of a beat that no step took yet.
    pub(super) beat: Option<f32>,
    /// The seconds since the last beat that a step took.
    pub(super) quiet: f32,
    /// The seconds since the start of the effect.
    pub(super) clock: f32,
    pub(super) seed: &'a mut u64,
    /// The frame that the light shows.
    pub(super) frame: &'a mut Vec<Rgb>,
}

impl Cx<'_> {
    /// Take the beat that waits, and start the quiet time again.
    pub(super) fn take(&mut self) -> Option<f32> {
        let beat = self.beat.take();
        if beat.is_some() {
            self.quiet = 0.0;
        }
        beat
    }

    pub(super) fn idle(&self) -> bool {
        self.quiet >= IDLE_S
    }

    /// Below `bound`. 0 when `bound` is 0.
    pub(super) fn random(&mut self, bound: usize) -> usize {
        let x = xorshift(self.seed);
        usize::try_from(x % bound.max(1) as u64).unwrap_or(0)
    }

    /// `0..count` in a random order.
    pub(super) fn shuffled(&mut self, count: usize) -> Vec<usize> {
        let mut order: Vec<usize> = (0..count).collect();
        for at in (1..count).rev() {
            let other = self.random(at + 1);
            order.swap(at, other);
        }
        order
    }

    /// Every zone in one color.
    pub(super) fn fill(&mut self, color: Rgb) {
        self.frame.clear();
        self.frame.resize(self.zones, color);
    }

    pub(super) fn draw(&mut self, colors: impl IntoIterator<Item = Rgb>) {
        self.frame.clear();
        self.frame.extend(colors.into_iter().take(self.zones));
        self.frame.resize(self.zones, BLACK);
    }
}

/// One effect.
pub(super) trait Fx: Send {
    /// Draw the next frame into [`Cx::frame`] if it changes, and give the
    /// wait before the next step, in ms.
    fn step(&mut self, cx: &mut Cx<'_>) -> f32;
}

/// A light of one zone takes [`mono::Mono`] for every effect.
fn start(effect: Effect, zones: usize) -> Box<dyn Fx> {
    if zones == 1 {
        return Box::new(mono::Mono::default());
    }
    match effect {
        Effect::Pulse => Box::new(flash::Pulse::default()),
        Effect::Flash => Box::new(flash::Flash::new(zones)),
        Effect::Keys => Box::new(flash::Keys::new(zones)),
        Effect::Level => Box::new(meter::Level::default()),
        Effect::Sweep => Box::new(meter::Sweep::new(zones)),
        Effect::Bloom => Box::new(meter::Bloom::default()),
        Effect::Glide => Box::new(travel::Glide::default()),
        Effect::Orbit => Box::new(travel::Orbit::new(zones)),
        Effect::Ripple => Box::new(travel::Ripple::new(zones)),
        Effect::Bounce => Box::new(bounce::Bounce::new(zones)),
        Effect::Mosaic => Box::new(sparkle::Mosaic::new(zones)),
        Effect::Sparks => Box::new(sparkle::Sparks::new(zones)),
        Effect::Chase => Box::new(beat::Chase::default()),
        Effect::PingPong => Box::new(beat::PingPong::default()),
        Effect::Rotate => Box::new(beat::Rotate::default()),
    }
}

/// The state of one light from tick to tick.
#[derive(Default)]
pub(crate) struct State {
    /// The beat count of the last tick. `None` before the first tick.
    beats: Option<u64>,
    seed: u64,
    running: Option<(Effect, usize, Box<dyn Fx>)>,
    beat: Option<f32>,
    quiet: f32,
    clock: f32,
    /// The time to the next step, in seconds.
    wait: f32,
    frame: Vec<Rgb>,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State")
            .field("beats", &self.beats)
            .finish_non_exhaustive()
    }
}

impl State {
    pub(crate) fn seeded(seed: u64) -> Self {
        Self {
            seed: seed | 1,
            ..Self::default()
        }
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
    let new = state
        .beats
        .map_or(0, |last| analysis.beats.saturating_sub(last));
    state.beats = Some(analysis.beats);
    if zones == 0 {
        return Vec::new();
    }
    if new > 0 {
        state.beat = Some(analysis.energy);
    }
    if state
        .running
        .as_ref()
        .is_none_or(|(effect, count, _)| (*effect, *count) != (look.effect, zones))
    {
        state.running = Some((look.effect, zones, start(look.effect, zones)));
        state.frame = vec![BLACK; zones];
        state.wait = 0.0;
        state.seed |= 1;
    }
    let Some((_, _, fx)) = state.running.as_mut() else {
        return Vec::new();
    };
    state.wait -= dt;
    let mut steps = 0;
    while state.wait <= 0.0 && steps < MOST_STEPS {
        let mut cx = Cx {
            look,
            zones,
            beat: state.beat,
            quiet: state.quiet,
            clock: state.clock,
            seed: &mut state.seed,
            frame: &mut state.frame,
        };
        let ms = fx.step(&mut cx);
        (state.beat, state.quiet) = (cx.beat, cx.quiet);
        let wait = ((ms / QUANTUM_MS).ceil().max(1.0) * QUANTUM_MS * look.pace) / 1000.0;
        state.wait += wait;
        state.quiet += wait;
        state.clock += wait;
        steps += 1;
    }
    state.wait = state.wait.max(-0.25);
    state.frame.resize(zones, BLACK);
    state.frame.clone()
}

/// One step of xorshift: the next value, which is also the new seed.
pub(crate) fn xorshift(seed: &mut u64) -> u64 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *seed = x;
    x
}
