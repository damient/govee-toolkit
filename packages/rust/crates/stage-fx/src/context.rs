//! What an effect knows about the room, the layer and the music at creation.
//!
//! The host passes it once, as JSON, to `stage_create`.

use serde::{Deserialize, Serialize};

use crate::manifest::Kind;
use crate::params::LightRef;

/// The room, the layer and the music, as the effect sees them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Context {
    /// The box around every pixel of the room, before `zoom`.
    pub bounds: Bounds,
    /// Every light of the room, in the order of the room.
    pub lights: Vec<LightInfo>,
    /// The device ids that an effect walks: `cycle` of the scene.
    pub cycle: Vec<String>,
    /// The time span of the layer.
    pub layer: Span,
    /// Facts of the music that do not change with time.
    pub music: MusicInfo,
}

/// A box, in metres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    /// The corner nearest to the origin.
    pub lo: [f32; 3],
    /// The opposite corner.
    pub hi: [f32; 3],
    /// The middle of the box.
    pub center: [f32; 3],
}

/// One light of the room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LightInfo {
    /// The device id.
    pub id: String,
    /// The kind of its pixels.
    pub kind: Kind,
    /// The centroid of its pixels, in metres.
    pub center: [f32; 3],
    /// Its pixel count.
    pub pixels: u32,
}

/// A time span, in seconds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Span {
    /// The start.
    pub from: f64,
    /// The end. The duration of the track when the layer gives none.
    pub to: f64,
}

/// The key of the music.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Key {
    /// The name of the tonic, for example `A`.
    #[serde(default)]
    pub tonic: String,
    /// The pitch class of the tonic, 0 (C) to 11.
    #[serde(default)]
    pub pitch_class: u32,
    /// `major` or `minor`.
    #[serde(default)]
    pub mode: String,
    /// 0 to 1.
    #[serde(default)]
    pub confidence: f32,
}

/// A section of the music.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Section {
    /// The start, in seconds.
    pub start: f64,
    /// The end, in seconds.
    pub end: f64,
    /// The label, for example `chorus`.
    #[serde(default)]
    pub label: String,
}

/// Facts of the music that do not change with time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MusicInfo {
    /// The duration, in seconds.
    pub duration: f64,
    /// The tempo, in beats per minute.
    pub tempo: f64,
    /// The mean time between two beats, in seconds.
    pub period: f64,
    /// The key, when the music data gives one.
    #[serde(default)]
    pub key: Option<Key>,
    /// The sections.
    #[serde(default)]
    pub sections: Vec<Section>,
}

impl Context {
    /// The center of a light, or of the room for `center`.
    #[must_use]
    pub fn point(&self, name: &str) -> Option<[f32; 3]> {
        if name == "center" {
            return Some(self.bounds.center);
        }
        self.lights.iter().find(|l| l.id == name).map(|l| l.center)
    }

    /// The position of a [`LightRef`]. `i` picks the light of `cycle`, and
    /// wraps. A name that the room does not hold gives the center.
    #[must_use]
    pub fn origin(&self, at: &LightRef, i: usize) -> [f32; 3] {
        match at {
            LightRef::At(p) => *p,
            LightRef::Center => self.bounds.center,
            LightRef::Device(id) => self.point(id).unwrap_or(self.bounds.center),
            LightRef::Cycle => match self.cycle.len() {
                0 => self.bounds.center,
                n => self
                    .cycle
                    .get(i % n)
                    .and_then(|id| self.point(id))
                    .unwrap_or(self.bounds.center),
            },
        }
    }

    /// The lights that hold a chain of pixels: the strips and the lamps.
    pub fn chains(&self) -> impl Iterator<Item = &LightInfo> {
        self.lights
            .iter()
            .filter(|l| matches!(l.kind, Kind::Strip | Kind::Lamp))
    }

    /// Four corners of the room box that span it: `lo`, `hi`, and two
    /// opposite corners between them.
    #[must_use]
    pub fn corners(&self) -> [[f32; 3]; 4] {
        let Bounds { lo, hi, .. } = self.bounds;
        [lo, hi, [lo[0], hi[1], lo[2]], [hi[0], lo[1], hi[2]]]
    }
}
