//! `track.json` and `stages.json`. `docs/stage.md`, "Storage".

use serde::{Deserialize, Serialize};

/// The audio formats of a track.
pub const AUDIO_EXTENSIONS: [&str; 5] = ["mp3", "wav", "flac", "ogg", "m4a"];

/// `tracks/<track id>/track.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Track {
    /// `1`.
    pub version: u32,
    /// The title that the Library shows.
    pub title: String,
    /// The audio file name in the track folder: `audio.<ext>`.
    pub audio: String,
    /// Seconds.
    pub duration: f64,
}

/// `stages.json`: the 3D layout of each room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StagesFile {
    /// `0.1.0`.
    pub version: String,
    /// One entry per room that has a layout.
    #[serde(default)]
    pub stages: Vec<Stage>,
}

/// The layout of one room. Units are metres, the origin is a floor corner,
/// `z` is up.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    /// The room id of `rooms.json`.
    pub room: String,
    /// `[width, depth, height]`.
    pub size: [f64; 3],
    /// The furniture.
    #[serde(default)]
    pub objects: Vec<StageObject>,
    /// The placed lights.
    #[serde(default)]
    pub lights: Vec<Placement>,
}

/// A block of furniture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageObject {
    /// Unique in the stage.
    pub id: String,
    /// The label.
    #[serde(default)]
    pub label: String,
    /// `#rrggbb`.
    #[serde(default)]
    pub color: String,
    /// The corner nearest to the origin.
    pub position: [f64; 3],
    /// `[width, depth, height]`.
    pub size: [f64; 3],
}

/// The place of one light.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    /// The device id.
    pub device: String,
    /// The base of a lamp, or the place of any light without a path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 3]>,
    /// The axis of a lamp. `[0, 0, 1]` when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up: Option<[f64; 3]>,
    /// Where column 0 of a lamp faces. `[1, 0, 0]` when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<[f64; 3]>,
    /// The joints of a strip, 25 cm apart. The first joint is segment 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Vec<[f64; 3]>>,
}

impl StagesFile {
    /// The layout of a room.
    #[must_use]
    pub fn stage(&self, room: &str) -> Option<&Stage> {
        self.stages.iter().find(|s| s.room == room)
    }
}
