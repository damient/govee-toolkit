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

/// The layout of one room.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    /// The room id of `rooms.json`.
    pub room: String,
    /// `[width, depth, height]`.
    pub size: [f64; 3],
    /// An outdoor area: the views draw no walls. The height still bounds the
    /// layout.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outdoor: bool,
    /// The look of the floor in the views of Studio.
    #[serde(default, skip_serializing_if = "Floor::is_flat")]
    pub floor: Floor,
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
    /// What the block stands for.
    #[serde(default, skip_serializing_if = "ObjectKind::is_block")]
    pub kind: ObjectKind,
    /// The front of a screen or of a piece of furniture, on the floor, or
    /// the aim of a [`ObjectKind::Camera`]. `None` faces the room middle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<[f64; 3]>,
    /// The shelf count of a [`ObjectKind::Shelf`], 1 to 20. `None` is 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levels: Option<u32>,
    /// A [`ObjectKind::Tree`] with leaves. `None` is `true`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaves: Option<bool>,
    /// The shape of the crown of a [`ObjectKind::Tree`]. `None` is
    /// [`Foliage::Round`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foliage: Option<Foliage>,
    /// What covers the crown of a [`ObjectKind::Tree`]. `None` is
    /// [`Leaf::Broad`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf: Option<Leaf>,
    /// The shape of a [`ObjectKind::Block`]. `None` is a box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<BlockShape>,
    /// The wall thickness of a hollow [`BlockShape::Cylinder`], in metres,
    /// above 0 and below half of its thinner side. `None` is a full
    /// cylinder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<f64>,
    /// The trunk height of a [`ObjectKind::Tree`] under its crown, in
    /// metres, 0 to the height of `size`. `None` is 35 % of that height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trunk: Option<f64>,
    /// The vertical field of view of a [`ObjectKind::Camera`], in degrees,
    /// 10 to 150. `None` is 60.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fov: Option<f64>,
    /// A [`ObjectKind::Camera`] with an upright 9:16 frame. `None` is
    /// `false`, a 16:9 frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub portrait: Option<bool>,
}

/// The look of the floor. It changes no light.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Floor {
    /// One plain color.
    #[default]
    Flat,
    /// Small stones.
    Gravel,
    /// Grass.
    Grass,
}

impl Floor {
    #[allow(
        clippy::trivially_copy_pass_by_ref,
        reason = "`skip_serializing_if` passes a reference"
    )]
    fn is_flat(&self) -> bool {
        *self == Self::Flat
    }
}

/// What a block of the stage stands for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectKind {
    /// Furniture.
    #[default]
    Block,
    /// The screen that `DreamView` maps. A stage holds one at most.
    Screen,
    /// A shelf unit with `levels` shelves.
    Shelf,
    /// A chair.
    Chair,
    /// A sofa.
    Sofa,
    /// A tree, with or without `leaves`.
    Tree,
    /// A camera that looks along `facing`, with `fov`. It gives Studio a
    /// view of the room.
    Camera,
}

/// The shape of a plain block inside its `size`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockShape {
    /// An upright cylinder.
    Cylinder,
    /// An ellipsoid, a sphere when the three sides are equal.
    Sphere,
}

/// The shape of the crown of a tree inside its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Foliage {
    /// An ellipsoid.
    Round,
    /// An upright cone, the point at the top.
    Cone,
    /// An upright cylinder.
    Cylinder,
    /// A box.
    Box,
}

/// What covers the crown of a tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leaf {
    /// Broad leaves.
    Broad,
    /// Pine needles.
    Needle,
}

impl ObjectKind {
    // `skip_serializing_if` passes a reference.
    #[allow(clippy::trivially_copy_pass_by_ref)]
    fn is_block(&self) -> bool {
        *self == Self::Block
    }
}

/// The place of one light.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Placement {
    /// The device id.
    pub device: String,
    /// The base of a lamp, or the place of any light without a path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<[f64; 3]>,
    /// The axis of a lamp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub up: Option<[f64; 3]>,
    /// Where column 0 of a lamp faces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facing: Option<[f64; 3]>,
    /// The joints of a strip, 25 cm apart, or any joints when `free`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<Vec<[f64; 3]>>,
    /// A `path` that follows the real light, as a photo trace gives it, off the
    /// 25 cm grid.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub free: bool,
    /// The front of each light of a chain, one per joint of `path`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facings: Option<Vec<[f64; 3]>>,
    /// The place of each joint of `path` along the light: 0 at the first LED,
    /// 1 at the last one. A photo trace gives it from the marks of the light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub along: Option<Vec<f64>>,
}

impl StagesFile {
    /// The layout of a room.
    #[must_use]
    pub fn stage(&self, room: &str) -> Option<&Stage> {
        self.stages.iter().find(|s| s.room == room)
    }
}
