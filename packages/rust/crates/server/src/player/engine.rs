//! The seam between the player and `crates/stage`. The routes, the state
//! machine and the preview talk to [`Engine`] and [`Session`] alone.
//! [`Unavailable`] stands in until the engine, the audio output and the
//! streams land.

use std::fmt;
use std::path::PathBuf;

use govee_toolkit::DeviceId;
use serde::{Deserialize, Serialize};

use crate::model::{Scene, Stage};

/// What `load` reads before it gives the engine a track and a scene.
// The engine of `crates/stage` reads every field.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub(crate) struct Load {
    pub(crate) audio: PathBuf,
    /// The bytes of `music.json`.
    pub(crate) music: Vec<u8>,
    pub(crate) scene: Scene,
    /// The devices of the room in `rooms.json`, in order.
    pub(crate) devices: Vec<DeviceId>,
    /// `None` when the room has no layout yet.
    pub(crate) stage: Option<Stage>,
}

/// Where the frames go. The preview always gets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Output {
    /// The lights of the room, over `lan`.
    pub(crate) lights: bool,
    /// The audio output of this computer.
    pub(crate) audio: bool,
}

impl Default for Output {
    fn default() -> Self {
        Self {
            lights: true,
            audio: true,
        }
    }
}

/// A light or an effect that stopped. The others go ahead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fault {
    /// The device id, or `None` when the fault is not of one light.
    pub(crate) light: Option<String>,
    /// `<module id>/<effect id>`, or `None` when the fault is not of an
    /// effect.
    pub(crate) effect: Option<String>,
    pub(crate) error: String,
}

/// One preview frame: 3 bytes per pixel, in the order of the pixels of the
/// room.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frame {
    /// Seconds from the start of the audio.
    pub(crate) t: f64,
    pub(crate) rgb: Vec<u8>,
}

/// Why `load` failed.
#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// This build has no engine.
    Unavailable(String),
    /// The track, the music data or the scene does not load.
    Invalid(String),
}

pub(crate) trait Engine: Send + Sync + fmt::Debug {
    /// Builds the pixels of the room and creates the effects. Opens no
    /// output.
    fn load(&self, load: Load) -> Result<Box<dyn Session>, Refusal>;
}

/// A loaded track and scene. The position of the audio is the clock.
pub(crate) trait Session: Send + fmt::Debug {
    /// Opens the outputs that `output` turns on, then starts the clock.
    /// Answers the lights that failed to open.
    fn play(&mut self, output: Output) -> Vec<Fault>;
    /// Holds the clock and the last frame.
    fn pause(&mut self);
    /// Holds black, closes the streams, puts each bulb back, and moves the
    /// clock to 0.
    fn stop(&mut self);
    /// `t` is inside the duration: the player checks it.
    fn seek(&mut self, t: f64);
    /// Seconds.
    fn position(&self) -> f64;
    /// The duration of the audio, in seconds.
    fn duration(&self) -> f64;
    /// `true` once the audio reached its end.
    fn ended(&self) -> bool;
    /// Renders from now with `scene`, which targets the same room.
    fn scene(&mut self, scene: Scene) -> Result<(), String>;
    /// Opens or closes an output while the session plays.
    fn output(&mut self, output: Output) -> Vec<Fault>;
    /// Renders the frame at the position, and sends it to the lights when
    /// they are on.
    fn frame(&mut self) -> Frame;
    /// The faults since the last call: an effect that trapped, a stream
    /// that failed.
    fn faults(&mut self) -> Vec<Fault>;
}

/// The engine of a build without `crates/stage`: every load fails.
#[derive(Debug, Default)]
pub(crate) struct Unavailable;

impl Engine for Unavailable {
    fn load(&self, _: Load) -> Result<Box<dyn Session>, Refusal> {
        Err(Refusal::Unavailable(
            "this build of the server cannot play a scene yet".to_owned(),
        ))
    }
}

/// `GSF1`, `t` as f64, the pixel count as u32, then the RGB bytes. Little
/// endian.
pub(crate) fn encode(frame: &Frame) -> Vec<u8> {
    let count = u32::try_from(frame.rgb.len() / 3).unwrap_or(u32::MAX);
    let mut bytes = Vec::with_capacity(16 + frame.rgb.len());
    bytes.extend_from_slice(b"GSF1");
    bytes.extend_from_slice(&frame.t.to_le_bytes());
    bytes.extend_from_slice(&count.to_le_bytes());
    bytes.extend_from_slice(&frame.rgb);
    bytes
}
