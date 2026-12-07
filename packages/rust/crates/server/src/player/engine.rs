//! The seam between the player and what plays: the routes, the state
//! machine and the preview talk to [`Engine`] and [`Session`] alone.
//! `stage.rs` is the engine of the server.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::lights::LightPlan;
use crate::stage::{Modules, Music, RoomPixels, Scene};

/// The audio of a track, or the silence of a scene with no track.
#[derive(Debug, Clone)]
pub(crate) struct Audio {
    /// The audio file, or `None` for a scene with no track. A build without
    /// the audio output does not read it.
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub(crate) path: Option<PathBuf>,
    /// `duration` of `track.json`, or of a scene with no track, in seconds.
    /// A clock with no audio file keeps the time with it.
    pub(crate) duration: f64,
}

/// What `load` reads before it gives the engine a track and a scene.
#[derive(Debug, Clone)]
pub(crate) struct Load {
    pub(crate) audio: Audio,
    pub(crate) music: Arc<Music>,
    pub(crate) scene: Scene,
    pub(crate) room: RoomPixels,
    pub(crate) modules: Modules,
    /// One per light of `room`, in room order: `lan.rs` takes the bytes of
    /// a plan by its index.
    pub(crate) plans: Vec<LightPlan>,
    /// The lights of the room in `rooms.json`, placed in the layout or not.
    /// A `cues` scene sends to each of them.
    pub(crate) devices: Vec<govee_toolkit::DeviceId>,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// The track, the music data or the scene does not load.
    Invalid(String),
}

pub(crate) trait Engine: Send + Sync + fmt::Debug {
    /// Builds the pixels of the room and creates the effects. Opens no
    /// output.
    fn load(&self, load: Load) -> Result<Box<dyn Session>, Refusal>;
    /// A session that plays `audio` alone: it renders no pixel and opens
    /// no light.
    fn listen(&self, audio: Audio) -> Result<Box<dyn Session>, Refusal>;
}

/// A loaded track, with a scene or alone. The position of the audio is the
/// clock.
pub(crate) trait Session: Send + fmt::Debug {
    /// Opens the outputs that `output` turns on, then starts the clock. A
    /// light that fails to open shows in [`Session::faults`].
    fn play(&mut self, output: Output);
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
    fn output(&mut self, output: Output);
    /// Renders the frame at the position, and sends it to the lights when
    /// they are on.
    fn frame(&mut self) -> Frame;
    /// The faults since the last call: an effect that trapped, a stream
    /// that failed.
    fn faults(&mut self) -> Vec<Fault>;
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
