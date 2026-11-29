//! The formats of `docs/stage.md` that `crates/stage` owns.
//!
//! These types are local stand-ins: replace this module with the types of
//! `crates/stage` when that crate is in the workspace. Each type checks what
//! the server needs to store and route a file. The engine checks the rest.
//! A key that a type does not name stays in `rest`, so a write keeps it.

mod manifest;
mod music;
mod scene;
mod stages;

pub(crate) use manifest::{Manifest, manifest};
pub(crate) use music::check_music;
pub(crate) use scene::Scene;
pub(crate) use stages::{STAGES_VERSION, Stage, Stages};

/// `track.json`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Track {
    pub(crate) version: u32,
    pub(crate) title: String,
    /// The file name of the audio, in the folder of the track.
    pub(crate) audio: String,
    /// Seconds.
    pub(crate) duration: f64,
}

pub(crate) fn finite(values: &[f64]) -> bool {
    values.iter().all(|v| v.is_finite())
}
