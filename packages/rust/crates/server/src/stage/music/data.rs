//! `music.json`, as the file holds it.

use std::collections::BTreeMap;

use govee_toolkit_stage_fx::abi::{Note, Word};
use govee_toolkit_stage_fx::{Key, Section};
use serde::{Deserialize, Serialize};

/// `music.json`, as the file holds it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MusicData {
    /// `1`.
    pub version: u32,
    /// Seconds.
    pub duration: f64,
    /// Frames per second of `series`.
    pub fps: f64,
    /// Beats per minute.
    pub tempo: f64,
    /// The key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<Key>,
    /// Beat times, in seconds.
    pub beats: Vec<f64>,
    /// Bar times, in seconds.
    pub downbeats: Vec<f64>,
    /// The sections.
    #[serde(default)]
    pub sections: Vec<Section>,
    /// The bands, 0 to 255, one value per frame.
    pub series: Series,
    /// 12 values 0 to 255 per beat.
    #[serde(default)]
    pub chroma: Vec<Vec<f64>>,
    /// `[t, strength]` by kind.
    #[serde(default)]
    pub events: BTreeMap<String, Vec<Vec<f64>>>,
    /// `[t0, t1, midi, amplitude]` by stem, by start.
    #[serde(default)]
    pub notes: BTreeMap<String, Vec<[f64; 4]>>,
    /// The sung words.
    #[serde(default)]
    pub words: Vec<WordData>,
}

/// `series` of `music.json`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Series {
    /// One array per band of the spectrum, one value per frame.
    #[serde(default)]
    pub spectrum: Vec<Vec<f64>>,
    /// The named bands.
    #[serde(flatten)]
    pub bands: BTreeMap<String, Vec<f64>>,
}

/// One entry of `words`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct WordData {
    /// The start, in seconds.
    pub t0: f64,
    /// The end of the transcribed word, in seconds.
    pub t1: f64,
    /// The end of the sung word, in seconds. `t1` when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<f64>,
    /// Lowercase, without punctuation.
    pub text: String,
    /// The probability, 0 to 1.
    #[serde(default)]
    pub p: f64,
}

/// The notes of each stem by start, and the longest note of the stem.
#[allow(clippy::cast_possible_truncation)]
pub(super) fn notes(data: BTreeMap<String, Vec<[f64; 4]>>) -> BTreeMap<String, (Vec<Note>, f64)> {
    let mut out = BTreeMap::new();
    for (stem, list) in data {
        let mut list: Vec<Note> = list
            .iter()
            .filter(|n| n.iter().all(|x| x.is_finite()))
            .map(|[t0, t1, midi, amp]| Note {
                t0: *t0,
                t1: *t1,
                midi: *midi as f32,
                amplitude: *amp as f32,
            })
            .collect();
        list.sort_by(|a, b| a.t0.total_cmp(&b.t0));
        let longest = list.iter().map(|n| n.t1 - n.t0).fold(0.0, f64::max);
        out.insert(stem, (list, longest));
    }
    out
}

/// The words by start, with their lowercase text. A word lasts 0.2 s at
/// least, as `features.mjs`.
#[allow(clippy::cast_possible_truncation)]
pub(super) fn words(data: Vec<WordData>) -> Vec<(Word, String)> {
    let mut words: Vec<WordData> = data.into_iter().filter(|w| w.t0.is_finite()).collect();
    words.sort_by(|a, b| a.t0.total_cmp(&b.t0));
    words
        .into_iter()
        .enumerate()
        .map(|(i, w)| {
            let word = Word {
                t0: w.t0,
                t1: w.t1,
                end: w.end.unwrap_or(w.t1).max(w.t0 + 0.2),
                p: w.p as f32,
                index: u32::try_from(i).unwrap_or(u32::MAX),
            };
            (word, w.text.to_lowercase())
        })
        .collect()
}
