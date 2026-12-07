//! `music.json`, and the reads of it at any time `t`. `docs/stage.md`,
//! "`music.json`".

// The interpolation keeps the one-letter names of `features.mjs`.
#![allow(clippy::many_single_char_names)]

use std::collections::BTreeMap;

use crate::stage::check::Problem;
use crate::stage::fx::{Band, Bands, Event, FrameState, Grid, MusicInfo, Note, Word};

mod data;

pub use data::{MusicData, Series, WordData};

/// The tempo of [`Music::silent`], in beats per minute.
pub const SILENT_TEMPO: f64 = 120.0;

/// The music data, ready to read at any time.
#[derive(Debug, Clone)]
pub struct Music {
    info: MusicInfo,
    fps: f64,
    beats: Vec<f64>,
    downbeats: Vec<f64>,
    bands: [Vec<f32>; 8],
    spectrum: Vec<Vec<f32>>,
    chroma: Vec<[f32; 12]>,
    events: BTreeMap<String, Vec<(f64, f32)>>,
    notes: BTreeMap<String, (Vec<Note>, f64)>,
    words: Vec<(Word, String)>,
    /// The longest `end - t0` of `words`, plus a slack for the rounding.
    longest_word: f64,
}

#[allow(clippy::cast_possible_truncation)]
fn byte(v: f64) -> f32 {
    (v / 255.0) as f32
}

fn finite(path: &str, x: f64, above_zero: bool) -> Result<(), Problem> {
    if x.is_finite() && (!above_zero || x > 0.0) {
        Ok(())
    } else {
        Err(Problem {
            path: path.to_owned(),
            message: "must be a number above 0".to_owned(),
        })
    }
}

/// `true` when `lower`, a lowercase word, is `word` without case.
fn same(word: &str, lower: &str) -> bool {
    if word.is_ascii() {
        word.eq_ignore_ascii_case(lower)
    } else {
        word.to_lowercase() == lower
    }
}

/// The last index `i` with `xs[i] <= t`.
fn before<T>(xs: &[T], t: f64, key: impl Fn(&T) -> f64) -> Option<usize> {
    xs.partition_point(|x| key(x) <= t).checked_sub(1)
}

impl Music {
    /// Checks the data and prepares it.
    ///
    /// # Errors
    ///
    /// A [`Problem`] for a wrong version, a time that is not a number, or no
    /// `rms`.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn new(data: MusicData) -> Result<Self, Problem> {
        if data.version != 1 {
            return Err(Problem {
                path: "version".to_owned(),
                message: "must be 1".to_owned(),
            });
        }
        finite("duration", data.duration, true)?;
        finite("fps", data.fps, true)?;
        finite("tempo", data.tempo, true)?;
        if data.series.bands.get("rms").is_none_or(Vec::is_empty) {
            return Err(Problem {
                path: "series.rms".to_owned(),
                message: "is required".to_owned(),
            });
        }
        let mut beats = data.beats;
        let mut downbeats = data.downbeats;
        beats.retain(|t| t.is_finite());
        downbeats.retain(|t| t.is_finite());
        beats.sort_by(f64::total_cmp);
        downbeats.sort_by(f64::total_cmp);
        let period = match (beats.first(), beats.last()) {
            (Some(a), Some(b)) if beats.len() > 1 && b > a => (b - a) / (beats.len() - 1) as f64,
            _ => 60.0 / data.tempo,
        };
        let series = |b: Band| -> Vec<f32> {
            data.series
                .bands
                .get(b.name())
                .map(|v| v.iter().copied().map(byte).collect())
                .unwrap_or_default()
        };
        let bands = Band::ALL.map(series);
        let spectrum = data
            .series
            .spectrum
            .iter()
            .map(|s| s.iter().copied().map(byte).collect())
            .collect();
        let chroma = data
            .chroma
            .iter()
            .map(|c| {
                let mut a = [0.0; 12];
                for (o, v) in a.iter_mut().zip(c) {
                    *o = byte(*v);
                }
                a
            })
            .collect();
        let mut music = Self {
            info: MusicInfo {
                duration: data.duration,
                tempo: data.tempo,
                period,
                key: data.key,
                sections: data.sections,
            },
            fps: data.fps,
            beats,
            downbeats,
            bands,
            spectrum,
            chroma,
            events: BTreeMap::new(),
            notes: BTreeMap::new(),
            words: Vec::new(),
            longest_word: 0.0,
        };
        for (kind, list) in data.events {
            let mut list: Vec<(f64, f32)> = list
                .iter()
                .filter_map(|e| Some((*e.first()?, e.get(1).copied().unwrap_or(1.0) as f32)))
                .filter(|(t, _)| t.is_finite())
                .collect();
            list.sort_by(|a, b| a.0.total_cmp(&b.0));
            if kind == "kick" {
                // A kick counts only as much as the low end carries at its
                // time: in a quiet intro the percussive band also catches
                // clicks.
                for e in &mut list {
                    e.1 *= (2.2 * music.low(e.0)).min(1.0);
                }
            }
            music.events.insert(kind, list);
        }
        let mark = |xs: &[f64]| xs.iter().map(|t| (*t, 1.0)).collect::<Vec<_>>();
        music.events.insert("beat".to_owned(), mark(&music.beats));
        music
            .events
            .insert("bar".to_owned(), mark(&music.downbeats));
        music.notes = data::notes(data.notes);
        music.words = data::words(data.words);
        music.longest_word = music
            .words
            .iter()
            .map(|(w, _)| w.end - w.t0)
            .fold(0.0, f64::max)
            + 1e-6;
        Ok(music)
    }

    /// The music of a scene with no track: no beat, no event, every band
    /// at 0. The grids run at the nominal tempo [`SILENT_TEMPO`].
    #[must_use]
    pub fn silent(duration: f64) -> Self {
        Self {
            info: MusicInfo {
                duration,
                tempo: SILENT_TEMPO,
                period: 60.0 / SILENT_TEMPO,
                key: None,
                sections: Vec::new(),
            },
            fps: 1.0,
            beats: Vec::new(),
            downbeats: Vec::new(),
            bands: Default::default(),
            spectrum: Vec::new(),
            chroma: Vec::new(),
            events: BTreeMap::new(),
            notes: BTreeMap::new(),
            words: Vec::new(),
            longest_word: 0.0,
        }
    }

    /// The facts that do not change with time.
    #[must_use]
    pub fn info(&self) -> &MusicInfo {
        &self.info
    }

    /// The duration, in seconds.
    #[must_use]
    pub fn duration(&self) -> f64 {
        self.info.duration
    }

    /// The value of one series at `t`, interpolated between frames.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    fn interpolate(&self, xs: &[f32], t: f64) -> f32 {
        let n = xs.len();
        if n < 2 {
            return xs.first().copied().unwrap_or(0.0);
        }
        let x = t * self.fps;
        let i = x.floor().clamp(0.0, (n - 2) as f64) as usize;
        let k = (x - i as f64).clamp(0.0, 1.0) as f32;
        let a = xs.get(i).copied().unwrap_or(0.0);
        let b = xs.get(i + 1).copied().unwrap_or(a);
        a + (b - a) * k
    }

    /// The value of one band at `t`, 0 to 1.
    #[must_use]
    pub fn band(&self, band: Band, t: f64) -> f32 {
        self.bands
            .get(band.index())
            .map_or(0.0, |xs| self.interpolate(xs, t))
    }

    fn low(&self, t: f64) -> f32 {
        self.band(Band::Sub, t).max(self.band(Band::Bass, t))
    }

    /// The place of `t` in a grid of marks, `p` seconds apart past the last.
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    fn grid(xs: &[f64], t: f64, p: f64) -> Grid {
        if xs.is_empty() {
            // No mark ever comes: the phase wraps, so that it stays 0 to 1.
            let total = t / p;
            return Grid {
                index: -1,
                phase: total.rem_euclid(1.0),
                total,
            };
        }
        let Some(i) = before(xs, t, |x| *x) else {
            let first = xs.first().copied().unwrap_or(0.0);
            // Not `total + 1`: it goes under 0 more than one period before the
            // first mark.
            let total = (t - first) / p;
            return Grid {
                index: -1,
                phase: total.rem_euclid(1.0),
                total,
            };
        };
        let at = xs.get(i).copied().unwrap_or(0.0);
        let next = xs.get(i + 1).copied().unwrap_or(at + p);
        let phase = (t - at) / (next - at);
        Grid {
            index: i32::try_from(i).unwrap_or(i32::MAX),
            phase: phase.min(1.0),
            total: i as f64 + phase,
        }
    }

    /// Fills the music part of a frame state at `t`: the bands, the
    /// spectrum, the grids, the chroma, the tempo. `t` and `dt` stay.
    #[allow(clippy::cast_possible_truncation)]
    pub fn fill(&self, t: f64, state: &mut FrameState) {
        let t = t.max(0.0);
        state.bands = Bands(Band::ALL.map(|b| self.band(b, t)));
        state.spectrum.clear();
        state
            .spectrum
            .extend(self.spectrum.iter().map(|s| self.interpolate(s, t)));
        state.beat = Self::grid(&self.beats, t, self.info.period);
        state.bar = Self::grid(&self.downbeats, t, self.info.period * 4.0);
        let n = self.chroma.len();
        let i = usize::try_from(state.beat.index + 1)
            .unwrap_or(0)
            .min(n.saturating_sub(1));
        state.chroma = self.chroma.get(i).copied().unwrap_or([0.0; 12]);
        state.period = self.info.period as f32;
        state.tempo = self.info.tempo as f32;
    }

    /// The events of one kind in `(t0, t1]`. `beat` and `bar` come from the
    /// grids, and the strength of a `kick` is scaled by the low end.
    pub fn events(&self, kind: &str, t0: f64, t1: f64, out: &mut Vec<Event>) {
        out.clear();
        let Some(xs) = self.events.get(kind) else {
            return;
        };
        let start = before(xs, t0, |e| e.0).map_or(0, |i| i + 1);
        for (i, (t, s)) in xs.iter().enumerate().skip(start) {
            if *t > t1 {
                break;
            }
            out.push(Event {
                t: *t,
                strength: *s,
                index: u32::try_from(i).unwrap_or(u32::MAX),
            });
        }
    }

    /// The notes of one stem that sound at some time in `[t0, t1]`, by start.
    pub fn notes(&self, stem: &str, t0: f64, t1: f64, out: &mut Vec<Note>) {
        out.clear();
        let Some((xs, longest)) = self.notes.get(stem) else {
            return;
        };
        let start = before(xs, t0 - longest, |n| n.t0).unwrap_or(0);
        out.extend(
            xs.iter()
                .skip(start)
                .take_while(|n| n.t0 <= t1)
                .filter(|n| n.t1 >= t0),
        );
    }

    /// The words that match `pattern` and sound at some time in `[t0, t1]`,
    /// by start. `pattern` holds `|`-separated words, each matched whole and
    /// without case. An empty pattern matches every word.
    pub fn words(&self, pattern: &str, t0: f64, t1: f64, out: &mut Vec<Word>) {
        out.clear();
        let wanted = || pattern.split('|').map(str::trim).filter(|w| !w.is_empty());
        let every = wanted().next().is_none();
        let start = self
            .words
            .partition_point(|(w, _)| w.t0 + self.longest_word < t0);
        out.extend(
            self.words
                .iter()
                .skip(start)
                .take_while(|(w, _)| w.t0 <= t1)
                .filter(|(w, text)| w.end >= t0 && (every || wanted().any(|p| same(p, text))))
                .map(|(w, _)| *w),
        );
    }

    /// `[t0, end]` of each word that matches `pattern`, then each entry of
    /// `add`, by start. An empty pattern matches no word here.
    #[must_use]
    pub fn word_spans(&self, pattern: &str, add: &[[f64; 2]]) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        if !pattern.trim().is_empty() {
            let mut words = Vec::new();
            self.words(pattern, f64::NEG_INFINITY, f64::INFINITY, &mut words);
            out.extend(words.iter().map(|w| (w.t0, w.end)));
        }
        out.extend(add.iter().map(|[a, b]| (*a, *b)));
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }
}
