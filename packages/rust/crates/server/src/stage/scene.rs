//! The scene file: `scenes/<scene id>.json`. `docs/stage.md`, "Scene".

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::stage::fx::{Band, Kind};

/// The palette of a scene that gives none.
pub const DEFAULT_STOPS: [&str; 3] = ["#ff2a6d", "#7b2cff", "#05d9e8"];

/// A scene: one room, a stack of layers, and one track or a duration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// `1`.
    pub version: u32,
    /// The name that the Library shows.
    #[serde(default)]
    pub name: String,
    /// The room id.
    pub room: String,
    /// The duration of a scene with no track, in seconds. A scene of a
    /// track takes the duration of the track and gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// Moves the lights later (+) or earlier (-) against the sound, in ms.
    #[serde(default)]
    pub offset_ms: f64,
    /// The gain, the gamma and the low-pass of the whole scene.
    #[serde(default)]
    pub master: Master,
    /// How the player drives the bulbs.
    #[serde(default)]
    pub bulbs: Bulbs,
    /// The palette timeline.
    #[serde(default = "default_palettes")]
    pub palettes: Vec<PaletteEntry>,
    /// The device ids that an effect walks. Every light of the room when
    /// missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cycle: Option<Vec<String>>,
    /// The settings of each light, by device id.
    #[serde(default)]
    pub lights: BTreeMap<String, LightSettings>,
    /// The rows of the timeline. A row has no effect on the render.
    #[serde(default)]
    pub rows: Vec<Row>,
    /// The layers, bottom first.
    #[serde(default)]
    pub layers: Vec<Layer>,
}

fn default_palettes() -> Vec<PaletteEntry> {
    vec![PaletteEntry {
        from: 0.0,
        fade: 2.0,
        stops: DEFAULT_STOPS.iter().map(|s| (*s).to_owned()).collect(),
    }]
}

/// `master` of a scene.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Master {
    /// Multiplies every pixel.
    #[serde(default = "one")]
    pub gain: f64,
    /// The gamma of the byte conversion.
    #[serde(default = "gamma")]
    pub gamma: f64,
    /// The time constant of the low-pass when a pixel brightens, in seconds.
    #[serde(default = "attack")]
    pub attack: f64,
    /// The time constant of the low-pass when a pixel dims, in seconds.
    #[serde(default = "release")]
    pub release: f64,
}

impl Default for Master {
    fn default() -> Self {
        Self {
            gain: one(),
            gamma: gamma(),
            attack: attack(),
            release: release(),
        }
    }
}

/// `bulbs` of a scene.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bulbs {
    /// A bulb fades to a new color on its own. The player sends the color
    /// this long before a beat, so that the fade lands on the beat. Seconds,
    /// 0 to 1.
    #[serde(default = "lead")]
    pub lead: f64,
}

impl Default for Bulbs {
    fn default() -> Self {
        Self { lead: lead() }
    }
}

fn lead() -> f64 {
    0.25
}
fn one() -> f64 {
    1.0
}
fn gamma() -> f64 {
    1.3
}
fn attack() -> f64 {
    0.07
}
fn release() -> f64 {
    0.18
}
fn two() -> f64 {
    2.0
}

/// One step of a palette timeline: from `from`, the palette crosses to
/// `stops` in `fade` seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaletteEntry {
    /// Seconds.
    #[serde(default)]
    pub from: f64,
    /// Seconds.
    #[serde(default = "two")]
    pub fade: f64,
    /// `#rrggbb` colors.
    pub stops: Vec<String>,
}

/// `lights.<device id>` of a scene.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LightSettings {
    /// Multiplies the pixels of the light, after `master.gain`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gain: Option<f64>,
    /// Spreads the pixels about their center for the effects. 5 for a lamp,
    /// 1 for other kinds, when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoom: Option<f64>,
    /// Overrides `master.attack` for the light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<f64>,
    /// Overrides `master.release` for the light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<f64>,
    /// The brightness that the player sets, 1 to 100.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brightness: Option<u8>,
    /// The stream rate, in frames per second. The player uses 30 when
    /// missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate_hz: Option<f64>,
    /// The gradient of the stream.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<bool>,
    /// The zone count of the stream.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zones: Option<Zones>,
}

/// A zone count, or a timeline of zone counts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Zones {
    /// One count for the whole scene.
    Count(u32),
    /// From each `from`, the count `zones`.
    Steps(Vec<ZoneStep>),
}

/// One step of a [`Zones`] timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneStep {
    /// Seconds.
    pub from: f64,
    /// The zone count.
    pub zones: u32,
}

/// A row of the timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    /// Unique in the scene.
    pub id: String,
    /// The label of the row.
    #[serde(default)]
    pub label: String,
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
