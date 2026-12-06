//! The scene file: `scenes/<scene id>.json`. `docs/stage.md`, "Scene".

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use super::layer::{Blend, Duck, Fade, Layer, LayerPalette, Modulate};
use crate::stage::cue::Cue;

/// The palette of a scene that gives none.
pub const DEFAULT_STOPS: [&str; 3] = ["#ff2a6d", "#7b2cff", "#05d9e8"];

/// What the timeline of a scene holds. Fixed at the creation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Layers of effects, streamed.
    #[default]
    Stream,
    /// Cues of native commands. No stream opens.
    Cues,
}

/// A scene: one room, a stack of layers or a list of cues, and one track or
/// a duration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// `1`.
    pub version: u32,
    /// `stream` or `cues`.
    #[serde(default)]
    pub mode: Mode,
    /// The name that the Library shows.
    #[serde(default)]
    pub name: String,
    /// The room id.
    pub room: String,
    /// Home and the menu bar panel of Studio show the scene. A copy is not a
    /// favorite.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub favorite: bool,
    /// The duration of a scene with no track, in seconds. A scene of a
    /// track takes the duration of the track and gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// Moves the lights later (+) or earlier (-) against the sound, in ms.
    #[serde(default)]
    pub offset_ms: f64,
    /// The gain, the gamma and the low-pass of the whole scene. `None` reads
    /// as the default: [`Scene::master`]. A `cues` scene gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<Master>,
    /// How the player drives the bulbs: [`Scene::bulbs`]. A `cues` scene
    /// gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bulbs: Option<Bulbs>,
    /// The palette timeline: [`Scene::palettes`]. A `cues` scene gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub palettes: Option<Vec<PaletteEntry>>,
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
    /// The layers, bottom first. A `cues` scene gives none.
    #[serde(default)]
    pub layers: Vec<Layer>,
    /// The cues. A `stream` scene gives none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<Cue>,
}

impl Scene {
    /// `master`, or its default.
    #[must_use]
    pub fn master(&self) -> Master {
        self.master.unwrap_or_default()
    }

    /// `bulbs`, or its default.
    #[must_use]
    pub fn bulbs(&self) -> Bulbs {
        self.bulbs.unwrap_or_default()
    }

    /// `palettes`, or the default palette.
    #[must_use]
    pub fn palettes(&self) -> Vec<PaletteEntry> {
        self.palettes.clone().unwrap_or_else(|| {
            vec![PaletteEntry {
                from: 0.0,
                fade: 2.0,
                stops: DEFAULT_STOPS.iter().map(|s| (*s).to_owned()).collect(),
            }]
        })
    }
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
    /// `cues` only: each cue of the light goes this many seconds before its
    /// `at`, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lead: Option<f64>,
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
