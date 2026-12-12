//! The beats of five frequency ranges, and the energy of each beat:
//! `docs/dreamview.md`, "Analysis".
//!
//! A range hits when its sum is above a share of its mean over the last
//! [`HISTORY`] blocks. The share falls when the range varies, after
//! F. Patin, "Beat Detection Algorithms" (2003).

use std::collections::VecDeque;
use std::f32::consts::PI;
use std::time::Duration;

use super::spectrum::{SIZE, fft};

/// The count of the frequency ranges.
pub const RANGES: usize = 5;

/// The ranges, in Hz: sub-bass, bass, low midrange, midrange, high midrange.
const EDGES: [(f32, f32); RANGES] = [
    (20.0, 60.0),
    (60.0, 250.0),
    (250.0, 500.0),
    (500.0, 2_000.0),
    (2_000.0, 5_000.0),
];
/// The factor on the share of each range: the low ranges need a larger jump.
const BIAS: [f32; RANGES] = [1.15, 1.15, 1.1, 1.05, 1.0];
/// The blocks of the mean, of the variance and of the normalization: 200 ms
/// at one block every 10 ms.
const HISTORY: usize = 20;
/// The sum that a range must pass to hit. A sum is on the scale of a block of
/// 10 ms with a transform scaled by `1 / sqrt(n)`, whatever the window: a
/// sine of amplitude 0.1 gives about 1.
const MINIMUM: f32 = 0.5;
/// The shortest time between two beats.
const GAP: Duration = Duration::from_millis(100);
/// A quiet source, such as a microphone, takes a gain that brings its
/// loudest recent sum to this level. A loud source keeps its sums: the gain
/// is 1 at least. A microphone 2 m from the speakers of a laptop measured
/// sums of 0.76 at most (2026-12-12), below [`MINIMUM`] most of the time.
const REFERENCE: f32 = 4.0;
/// The highest gain, so that the noise of a room stays below [`MINIMUM`].
const MOST_GAIN: f32 = 16.0;
/// How much the loudest recent sum keeps per second: half in about 5 s.
const RELEASE_PER_SECOND: f32 = 0.87;

/// What one block gives.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Block {
    /// Each range from 0 to 1 against its lowest and highest sum of the
    /// history, in steps of 0.1.
    pub(crate) ranges: [f32; RANGES],
    /// Whether the block is a beat.
    pub(crate) beat: bool,
    /// 0 to 1 in steps of 0.1: each range that hit halves the distance to its
    /// value, low range first, from 0. 0 when the block is no beat.
    pub(crate) energy: f32,
}

#[derive(Debug)]
pub(crate) struct Beats {
    window: Vec<f32>,
    re: Vec<f32>,
    im: Vec<f32>,
    sums: VecDeque<[f32; RANGES]>,
    /// The time since the last beat. `None` before the first beat.
    since: Option<Duration>,
    /// The loudest recent sum, before the gain.
    loudest: f32,
}

impl Beats {
    pub(crate) fn new() -> Self {
        #[allow(clippy::cast_precision_loss)]
        let last = (SIZE - 1) as f32;
        #[allow(clippy::cast_precision_loss)]
        let window = (0..SIZE)
            .map(|i| 0.54 - 0.46 * (2.0 * PI * i as f32 / last).cos())
            .collect();
        Self {
            window,
            re: vec![0.0; SIZE],
            im: vec![0.0; SIZE],
            sums: VecDeque::with_capacity(HISTORY + 1),
            since: None,
            loudest: REFERENCE / MOST_GAIN,
        }
    }

    /// Analyse the newest [`SIZE`] samples at `rate` Hz, `elapsed` after the
    /// block before.
    pub(crate) fn step(&mut self, samples: &[f32; SIZE], rate: u32, elapsed: Duration) -> Block {
        let sums = self.sums(samples, rate);
        let peak = sums.iter().copied().fold(0.0, f32::max);
        let release = RELEASE_PER_SECOND.powf(elapsed.as_secs_f32());
        self.loudest = (self.loudest * release).max(peak);
        let gain = (REFERENCE / self.loudest.max(f32::MIN_POSITIVE)).clamp(1.0, MOST_GAIN);
        let sums = sums.map(|sum| sum * gain);
        self.sums.push_back(sums);
        if self.sums.len() > HISTORY {
            self.sums.pop_front();
        }
        let mut hits = [false; RANGES];
        for (range, hit) in hits.iter_mut().enumerate() {
            *hit = self.hit(range, sums);
        }
        self.since = self.since.map(|since| since + elapsed);
        let mut beat = hits.contains(&true);
        if beat && self.since.is_some_and(|since| since < GAP) {
            beat = false;
        }
        if beat {
            self.since = Some(Duration::ZERO);
        }
        let ranges = std::array::from_fn(|range| self.normalized(range, sums));
        let mut energy = 0.0;
        if beat {
            for (value, _) in ranges.iter().zip(hits).filter(|(_, hit)| *hit) {
                energy = (energy + value) / 2.0;
            }
        }
        Block {
            ranges,
            beat,
            energy: tenth(energy),
        }
    }

    /// The sum of the magnitudes of each range, on the scale of [`MINIMUM`].
    fn sums(&mut self, samples: &[f32; SIZE], rate: u32) -> [f32; RANGES] {
        for (((re, im), window), sample) in self
            .re
            .iter_mut()
            .zip(&mut self.im)
            .zip(&self.window)
            .zip(samples)
        {
            *re = sample * window;
            *im = 0.0;
        }
        fft(&mut self.re, &mut self.im);
        #[allow(clippy::cast_precision_loss)]
        let (bin_hz, scale) = (
            rate as f32 / SIZE as f32,
            (rate as f32 / 100.0).sqrt() / SIZE as f32,
        );
        EDGES.map(|(low, high)| {
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let (first, end) = (
                (low / bin_hz).ceil() as usize,
                (high / bin_hz).ceil() as usize,
            );
            (first.max(1)..end.min(SIZE / 2))
                .map(|bin| {
                    let re = self.re.get(bin).copied().unwrap_or(0.0);
                    re.hypot(self.im.get(bin).copied().unwrap_or(0.0))
                })
                .sum::<f32>()
                * scale
        })
    }

    /// Whether `range` hits in `sums`, against the history.
    fn hit(&self, range: usize, sums: [f32; RANGES]) -> bool {
        let now = sums.get(range).copied().unwrap_or(0.0);
        if now <= MINIMUM {
            return false;
        }
        #[allow(clippy::cast_precision_loss)]
        let count = self.sums.len().max(1) as f32;
        let values = || self.sums.iter().filter_map(move |sums| sums.get(range));
        let mean = values().sum::<f32>() / count;
        let variance = values().map(|v| (v - mean).powi(2)).sum::<f32>() / count;
        let share =
            (-0.002_571_4 * variance + 1.514_285_7) * BIAS.get(range).copied().unwrap_or(1.0);
        now > share * mean
    }

    fn normalized(&self, range: usize, sums: [f32; RANGES]) -> f32 {
        let values = || self.sums.iter().filter_map(move |sums| sums.get(range));
        let low = values().copied().fold(f32::MAX, f32::min);
        let high = values().copied().fold(f32::MIN, f32::max);
        let now = sums.get(range).copied().unwrap_or(0.0);
        if high > low {
            tenth((now - low) / (high - low))
        } else {
            0.0
        }
    }
}

fn tenth(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing)]

    use super::*;

    const RATE: u32 = 48_000;
    const HOP: usize = 480;
    const STEP: Duration = Duration::from_millis(10);

    /// Run over `signal` one hop at a time.
    fn run(signal: &[f32]) -> Vec<Block> {
        let mut beats = Beats::new();
        let mut window = [0.0; SIZE];
        signal
            .chunks(HOP)
            .map(|hop| {
                window.copy_within(hop.len().., 0);
                window[SIZE - hop.len()..].copy_from_slice(hop);
                beats.step(&window, RATE, STEP)
            })
            .collect()
    }

    #[allow(clippy::cast_precision_loss)]
    fn time(i: usize) -> f32 {
        i as f32 / RATE as f32
    }

    /// A 100 Hz kick every `period` seconds from 0.2 s, over a quiet tone.
    fn kicks(seconds: f32, period: f32) -> Vec<f32> {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let count = (seconds * RATE as f32) as usize;
        (0..count)
            .map(|i| {
                let t = time(i);
                let since = (t - 0.2).rem_euclid(period);
                let kick = if t < 0.2 {
                    0.0
                } else {
                    0.8 * (-since / 0.04).exp() * (2.0 * PI * 100.0 * since).sin()
                };
                kick + 0.01 * (2.0 * PI * 3_000.0 * t).sin()
            })
            .collect()
    }

    #[test]
    fn each_kick_is_one_beat_with_its_energy() {
        let blocks = run(&kicks(4.2, 0.5));
        let beats: Vec<&Block> = blocks.iter().filter(|b| b.beat).collect();
        assert_eq!(beats.len(), 8, "{} beats", beats.len());
        for block in &beats {
            assert!(block.energy > 0.0 && block.energy <= 1.0, "{block:?}");
            assert!((block.energy * 10.0 - (block.energy * 10.0).round()).abs() < 1e-4);
        }
        assert!(blocks.iter().filter(|b| !b.beat).all(|b| b.energy == 0.0));
    }

    #[test]
    fn a_quiet_source_takes_a_gain_and_finds_the_same_beats() {
        let quiet: Vec<f32> = kicks(4.2, 0.5).iter().map(|s| s * 0.05).collect();
        let beats = run(&quiet).iter().filter(|b| b.beat).count();
        assert_eq!(beats, 8, "{beats} beats");
        let noise: Vec<f32> = (0..RATE as usize)
            .map(|i| 0.002 * (2.0 * PI * 3_000.0 * time(i)).sin())
            .collect();
        assert!(run(&noise)[HISTORY..].iter().all(|b| !b.beat));
    }

    #[test]
    fn two_beats_are_at_least_100_ms_apart() {
        let blocks = run(&kicks(3.0, 0.05));
        let at: Vec<usize> = (0..blocks.len()).filter(|&i| blocks[i].beat).collect();
        assert!(at.len() > 5, "{at:?}");
        assert!(at.windows(2).all(|pair| pair[1] - pair[0] >= 10), "{at:?}");
    }

    #[test]
    fn silence_and_a_steady_tone_are_no_beat() {
        assert!(run(&vec![0.0; RATE as usize]).iter().all(|b| !b.beat));
        let tone: Vec<f32> = (0..RATE as usize)
            .map(|i| 0.5 * (2.0 * PI * 1_000.0 * time(i)).sin())
            .collect();
        let blocks = run(&tone);
        assert!(blocks[HISTORY..].iter().all(|b| !b.beat));
    }

    #[test]
    fn the_ranges_follow_their_history_in_tenths() {
        let blocks = run(&kicks(2.0, 0.5));
        let bass: Vec<f32> = blocks.iter().map(|b| b.ranges[1]).collect();
        assert!(bass.iter().any(|&v| (v - 1.0).abs() < 1e-6));
        assert!(bass.iter().all(|&v| (0.0..=1.0).contains(&v)));
        assert!(
            bass.iter()
                .all(|v| (v * 10.0 - (v * 10.0).round()).abs() < 1e-4)
        );
    }
}
