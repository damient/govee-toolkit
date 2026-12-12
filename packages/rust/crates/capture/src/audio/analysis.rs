//! From the newest samples to an [`Analysis`]: the bands with a slow gain,
//! the level, the bass and the beats.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::Analysis;
use super::detect::Detector;
use super::spectrum::{FLOOR_DB, SIZE, Spectrum, within};

/// The bass ends at this frequency, in Hz.
const BASS_HZ: f32 = 150.0;
/// The lowest reference of the gain, on the 0 to 1 scale of the spectrum:
/// about -49 dB. A quieter source stays dim, so noise does not reach 1.
const QUIET_REFERENCE: f32 = 0.3;
/// How much the reference of the gain keeps per second, when the sound gets
/// quieter. It falls by half in about 7 s.
const RELEASE_PER_SECOND: f32 = 0.9;
/// A source that sends no sample for this long counts as silence. A loopback
/// sends nothing while nothing plays.
const QUIET: Duration = Duration::from_millis(100);

/// The newest samples of a source, mono, from -1 to 1.
#[derive(Debug)]
pub(crate) struct Ring {
    samples: VecDeque<f32>,
    rate: u32,
    heard: Instant,
}

impl Ring {
    pub(crate) fn new() -> Self {
        Self {
            samples: VecDeque::with_capacity(SIZE * 2),
            rate: 48_000,
            heard: Instant::now(),
        }
    }

    /// Add interleaved frames of `channels` samples each, as their mean.
    pub(crate) fn push(&mut self, interleaved: &[f32], channels: usize, rate: u32) {
        let channels = channels.max(1);
        #[allow(clippy::cast_precision_loss)]
        let scale = 1.0 / channels as f32;
        self.samples.extend(
            interleaved
                .chunks_exact(channels)
                .map(|frame| frame.iter().sum::<f32>() * scale),
        );
        self.rate = rate;
        self.heard = Instant::now();
        let extra = self.samples.len().saturating_sub(SIZE);
        self.samples.drain(..extra);
    }

    /// Copy the newest [`SIZE`] samples into `window`, oldest first, and
    /// give the sample rate. A silent source gives zeros.
    pub(crate) fn window(&self, window: &mut [f32; SIZE]) -> u32 {
        window.fill(0.0);
        if self.heard.elapsed() < QUIET {
            let start = SIZE.saturating_sub(self.samples.len());
            for (slot, sample) in window.iter_mut().skip(start).zip(&self.samples) {
                *slot = *sample;
            }
        }
        self.rate
    }
}

/// A gain that rises at once to the loudest value and falls slowly.
#[derive(Debug)]
struct Gain {
    reference: f32,
}

impl Gain {
    fn new() -> Self {
        Self {
            reference: QUIET_REFERENCE,
        }
    }

    /// Follow `peak`, `elapsed` after the call before, and give the scale.
    fn follow(&mut self, peak: f32, elapsed: Duration) -> f32 {
        let release = RELEASE_PER_SECOND.powf(elapsed.as_secs_f32());
        self.reference = (self.reference * release).max(peak).max(QUIET_REFERENCE);
        1.0 / self.reference
    }
}

/// Turns windows of samples into analyses. It keeps the state of the gain
/// and of the beat detector between two calls.
#[derive(Debug)]
pub(crate) struct Analyser {
    spectrum: Spectrum,
    bands: Gain,
    level: Gain,
    detector: Detector,
    bass: std::ops::Range<usize>,
    last: Analysis,
}

impl Analyser {
    pub(crate) fn new() -> Self {
        Self {
            spectrum: Spectrum::new(),
            bands: Gain::new(),
            level: Gain::new(),
            detector: Detector::default(),
            bass: within(0.0, BASS_HZ),
            last: Analysis::default(),
        }
    }

    /// Analyse `window` at `rate` Hz, `elapsed` after the call before.
    pub(crate) fn step(&mut self, window: &[f32; SIZE], rate: u32, elapsed: Duration) -> Analysis {
        let raw = self.spectrum.bands(window, rate);
        let peak = raw.iter().copied().fold(0.0, f32::max);
        let scale = self.bands.follow(peak, elapsed);
        let bands = raw.map(|band| (band * scale).min(1.0));

        let raw_bass = raw
            .get(self.bass.clone())
            .unwrap_or(&[])
            .iter()
            .copied()
            .fold(0.0, f32::max);
        let bass = bands
            .get(self.bass.clone())
            .unwrap_or(&[])
            .iter()
            .copied()
            .fold(0.0, f32::max);

        let level = loudness(window);
        let level = (level * self.level.follow(level, elapsed)).min(1.0);

        let beat = self.detector.step(raw_bass);
        self.last = Analysis {
            seq: self.last.seq + 1,
            bands,
            level,
            bass,
            beats: self.last.beats + u64::from(beat),
        };
        self.last.clone()
    }
}

/// The RMS level of `window`, on the 0 to 1 scale of the spectrum.
fn loudness(window: &[f32; SIZE]) -> f32 {
    #[allow(clippy::cast_precision_loss)]
    let mean = window.iter().map(|s| s * s).sum::<f32>() / SIZE as f32;
    let db = 10.0 * mean.max(1e-18).log10();
    (1.0 - db / FLOOR_DB).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::indexing_slicing)]

    use std::f32::consts::PI;

    use super::super::spectrum::BANDS;
    use super::*;

    const RATE: u32 = 48_000;
    /// One analysis every 20 ms.
    const HOP: usize = 960;
    const STEP: Duration = Duration::from_millis(20);

    #[allow(clippy::cast_precision_loss)]
    fn time(i: usize) -> f32 {
        i as f32 / RATE as f32
    }

    /// Run the analyser over `signal`, one hop at a time.
    fn analyse(signal: &[f32]) -> Vec<Analysis> {
        let mut analyser = Analyser::new();
        let mut window = [0.0; SIZE];
        let mut out = Vec::new();
        for hop in signal.chunks(HOP) {
            window.copy_within(hop.len().., 0);
            let start = SIZE - hop.len();
            window[start..].copy_from_slice(hop);
            out.push(analyser.step(&window, RATE, STEP));
        }
        out
    }

    fn loudest(analysis: &Analysis) -> usize {
        let max = analysis.bands.iter().copied().fold(0.0, f32::max);
        analysis
            .bands
            .iter()
            .position(|&b| (b - max).abs() < f32::EPSILON)
            .unwrap_or(0)
    }

    #[test]
    fn a_sine_lights_its_own_band() {
        let signal: Vec<f32> = (0..RATE as usize)
            .map(|i| 0.5 * (2.0 * PI * 1000.0 * time(i)).sin())
            .collect();
        let last = analyse(&signal).pop().unwrap_or_default();
        let band = loudest(&last);
        assert!(within(800.0, 1250.0).contains(&band), "band {band}");
        assert!((last.bands[band] - 1.0).abs() < 0.01, "{:?}", last.bands);
        assert!(last.bass < 0.3, "bass {}", last.bass);
        assert!(last.level > 0.9, "level {}", last.level);
        assert_eq!(last.beats, 0);
    }

    #[test]
    fn a_bass_sine_lights_the_bass() {
        let signal: Vec<f32> = (0..RATE as usize)
            .map(|i| 0.5 * (2.0 * PI * 60.0 * time(i)).sin())
            .collect();
        let last = analyse(&signal).pop().unwrap_or_default();
        assert!(within(0.0, BASS_HZ).contains(&loudest(&last)));
        assert!(last.bass > 0.99, "bass {}", last.bass);
        assert!(last.bands[BANDS - 1] < 0.1);
    }

    #[test]
    fn each_kick_is_one_beat() {
        // Eight kicks, one every 500 ms, over a quiet hi-hat tone. A kick is
        // a 55 Hz sine that falls with a time constant of 40 ms.
        let signal: Vec<f32> = (0..4 * RATE as usize)
            .map(|i| {
                let t = time(i);
                let since = (t - 0.1).rem_euclid(0.5);
                let kick = if t < 0.1 {
                    0.0
                } else {
                    0.8 * (-since / 0.04).exp() * (2.0 * PI * 55.0 * since).sin()
                };
                kick + 0.02 * (2.0 * PI * 8000.0 * t).sin()
            })
            .collect();
        let analyses = analyse(&signal);
        let beats = analyses.last().map_or(0, |a| a.beats);
        assert_eq!(beats, 8, "{beats} beats");
        assert!(analyses.iter().any(|a| a.bass > 0.9));
    }

    #[test]
    fn silence_is_zero_and_no_beat() {
        let last = analyse(&vec![0.0; RATE as usize]).pop().unwrap_or_default();
        assert_eq!(last.bands, [0.0; BANDS]);
        assert!(last.level < f32::EPSILON);
        assert_eq!(last.beats, 0);
        assert_eq!(last.seq, 50);
    }

    #[test]
    fn the_ring_keeps_the_newest_samples_as_mono() {
        let mut ring = Ring::new();
        ring.push(&[1.0, 0.0, 0.5, 0.5], 2, 44_100);
        let mut window = [9.0; SIZE];
        assert_eq!(ring.window(&mut window), 44_100);
        assert_eq!(&window[SIZE - 2..], &[0.5, 0.5]);
        assert!(window[..SIZE - 2].iter().all(|&s| s == 0.0));
        ring.push(&vec![0.25; SIZE * 3], 1, 48_000);
        ring.window(&mut window);
        assert!(window.iter().all(|&s| (s - 0.25).abs() < f32::EPSILON));
    }
}
