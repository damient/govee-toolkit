//! A layer of a `stream` scene. `docs/stage.md`, "Layer".

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::scene::PaletteEntry;
use crate::stage::fx::{Band, Kind};

fn one() -> f64 {
    1.0
}

/// One layer: an effect over a time span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    /// Unique in the scene.
    pub id: String,
    /// The row id.
    #[serde(default)]
    pub row: String,
    /// `<module id>/<effect id>`. Empty for a layer that paints nothing and
    /// has no fault.
    #[serde(default)]
    pub effect: String,
    /// Seconds.
    #[serde(default)]
    pub from: f64,
    /// Seconds. The end of the track when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    /// Fade in and out, in seconds.
    #[serde(default)]
    pub fade: Fade,
    /// 0 to 1.
    #[serde(default = "one")]
    pub opacity: f64,
    /// How the colors of the layer join the buffer.
    #[serde(default)]
    pub blend: Blend,
    /// Skips the low-pass, and screens onto the smoothed result.
    #[serde(default)]
    pub sharp: bool,
    /// The pixel kinds that the layer paints. The kinds of the effect when
    /// missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kinds: Option<Vec<Kind>>,
    /// The device ids that the layer paints. All when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<Vec<String>>,
    /// The palette of the layer. The scene palette when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palette: Option<LayerPalette>,
    /// The opacity follows a band.
    #[serde(default, rename = "mod", skip_serializing_if = "Option::is_none")]
    pub modulate: Option<Modulate>,
    /// The layer dims while a word sounds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duck: Option<Duck>,
    /// The parameters of the effect.
    #[serde(default)]
    pub params: Map<String, Value>,
}

/// `fade` of a layer: one number for both ends, or `[in, out]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Fade {
    /// The same fade at both ends.
    Both(f64),
    /// `[in, out]`.
    Pair([f64; 2]),
}

impl Default for Fade {
    fn default() -> Self {
        Self::Both(1.0)
    }
}

impl Fade {
    /// `(in, out)`, in seconds.
    #[must_use]
    pub fn pair(self) -> (f64, f64) {
        match self {
            Self::Both(x) => (x, x),
            Self::Pair([a, b]) => (a, b),
        }
    }
}

/// `blend` of a layer. `docs/stage.md`, "Render", gives the formulas.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Blend {
    /// `1 - (1 - a)(1 - b)`.
    #[default]
    Screen,
    /// `a + b`.
    Add,
    /// The larger of `a` and `b`.
    Max,
    /// `a + (c - a) * o`.
    Over,
}

/// `palette` of a layer: stops, or a timeline as `palettes`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LayerPalette {
    /// One palette for the whole layer.
    Stops(Vec<String>),
    /// A palette timeline.
    Timeline(Vec<PaletteEntry>),
}

/// `mod` of a layer: the opacity follows a band.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Modulate {
    /// The band.
    pub by: Band,
    /// The opacity at silence.
    #[serde(default)]
    pub floor: f64,
    /// The opacity that the band adds at full level.
    #[serde(default = "one")]
    pub gain: f64,
    /// The rate at which the follower rises, per second.
    #[serde(default = "mod_attack")]
    pub attack: f64,
    /// The rate at which the follower falls, per second.
    #[serde(default = "mod_release")]
    pub release: f64,
}

fn mod_attack() -> f64 {
    30.0
}
fn mod_release() -> f64 {
    3.0
}

/// `duck` of a layer: the layer dims while a word sounds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Duck {
    /// `|`-separated words, matched whole. Empty matches none.
    #[serde(default)]
    pub words: String,
    /// `[t0, end]` of words that the transcription missed.
    #[serde(default)]
    pub add: Vec<[f64; 2]>,
    /// 0 to 1: how much the layer dims.
    #[serde(default = "depth")]
    pub depth: f64,
    /// Seconds after the end of a word before the layer comes back.
    #[serde(default = "duck_release")]
    pub release: f64,
}

fn depth() -> f64 {
    0.6
}
fn duck_release() -> f64 {
    0.6
}

impl Layer {
    /// `(module id, effect id)` of `effect`.
    #[must_use]
    pub fn effect_ref(&self) -> Option<(&str, &str)> {
        self.effect.split_once('/')
    }
}
