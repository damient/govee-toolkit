//! The routes, the state machine and the preview reach what plays through
//! [`Engine`] and [`Session`] alone. `stage.rs` implements them.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::lights::LightPlan;
use super::palettes::SceneLibrary;
use crate::stage::{Modules, Music, RoomPixels, Scene};

#[derive(Debug, Clone)]
pub(crate) struct Audio {
    /// `None` for a scene with no track.
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub(crate) path: Option<PathBuf>,
    /// Seconds. A clock with no audio file keeps the time with it.
    pub(crate) duration: f64,
    /// The id of the audio output, or `None` for the default output.
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub(crate) device: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct Load {
    pub(crate) audio: Audio,
    pub(crate) music: Arc<Music>,
    pub(crate) scene: Scene,
    pub(crate) room: RoomPixels,
    pub(crate) modules: Modules,
    /// One per light of `room`, in room order: `lan.rs` reads them by index.
    pub(crate) plans: Vec<LightPlan>,
    /// Every light of the room, placed or not: a `cues` scene sends to each.
    pub(crate) devices: Vec<govee_toolkit::DeviceId>,
    /// By device id: the cached scene library of each light that has one.
    pub(crate) scenes: BTreeMap<String, Arc<SceneLibrary>>,
    /// The lights show black for the lead-in and at the stop. The editor of
    /// a scene asks for it. Elsewhere a light goes from its look to the scene
    /// and back.
    pub(crate) blackout: bool,
    /// Without a blackout, the scene comes in over this time.
    pub(crate) transition: std::time::Duration,
}

/// Where the frames go. The preview always gets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Output {
    pub(crate) lights: bool,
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

/// What a user took on a light of a scene that plays. The player leaves
/// the rest of the light to the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Hold {
    /// The light leaves the scene: no frame, no command, and the stop does
    /// not put it back.
    Out,
    /// The light stays in the scene, and the player sends it no brightness.
    Level,
}

/// The lights that a user holds, while a program of Autopilot runs.
pub(crate) type Holds = BTreeMap<govee_toolkit::DeviceId, Hold>;

/// Percent, 1 to 100: the share of the brightness of the scene that the
/// player sends.
pub(crate) const FULL: u8 = 100;

/// A brightness of the scene under the room level. Never 0: 0 is out of
/// range for a light.
pub(crate) fn scaled(brightness: u8, level: u8) -> u8 {
    let value = u16::from(brightness) * u16::from(level.min(FULL)) / u16::from(FULL);
    u8::try_from(value).unwrap_or(FULL).max(1)
}

/// A light or an effect that stopped. The others go ahead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Fault {
    /// The device id, or `None` when the fault is not of one light.
    pub(crate) light: Option<String>,
    /// `<module id>/<effect id>`, or `None` when the fault is not of an effect.
    pub(crate) effect: Option<String>,
    pub(crate) error: String,
}

/// One preview frame: 3 bytes per pixel, in the pixel order of the room.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Frame {
    /// Seconds from the start of the audio.
    pub(crate) t: f64,
    pub(crate) rgb: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Refusal {
    Invalid(String),
}

pub(crate) trait Engine: Send + Sync + fmt::Debug {
    /// Opens no output.
    fn load(&self, load: Load) -> Result<Box<dyn Session>, Refusal>;
    /// Renders no pixel and opens no light.
    fn listen(&self, audio: Audio) -> Result<Box<dyn Session>, Refusal>;
}

/// The position of the audio is the clock.
pub(crate) trait Session: Send + fmt::Debug {
    /// A light that fails to open shows in [`Session::faults`].
    fn play(&mut self, output: Output);
    fn pause(&mut self);
    /// Closes the streams, puts each light back, and seeks to 0.
    fn stop(&mut self);
    /// `t` is inside the duration: the player checks it.
    fn seek(&mut self, t: f64);
    /// Seconds.
    fn position(&self) -> f64;
    fn duration(&self) -> f64;
    fn ended(&self) -> bool;
    /// `scene` must target the same room.
    fn scene(&mut self, scene: Scene) -> Result<(), String>;
    fn output(&mut self, output: Output);
    /// Also sends the frame to the lights when they are on.
    fn frame(&mut self) -> Frame;
    /// The faults since the last call.
    fn faults(&mut self) -> Vec<Fault>;
    /// Applies `holds` and the room `level`. The task ends when each light
    /// that left the scene closed its stream.
    fn hold(&mut self, holds: &Holds, level: u8) -> Option<tokio::task::JoinHandle<()>> {
        let _ = (holds, level);
        None
    }
}

/// `GSF1`, `t` as f64, the pixel count as u32, then RGB. Little endian.
pub(crate) fn encode(frame: &Frame) -> Vec<u8> {
    let count = u32::try_from(frame.rgb.len() / 3).unwrap_or(u32::MAX);
    let mut bytes = Vec::with_capacity(16 + frame.rgb.len());
    bytes.extend_from_slice(b"GSF1");
    bytes.extend_from_slice(&frame.t.to_le_bytes());
    bytes.extend_from_slice(&count.to_le_bytes());
    bytes.extend_from_slice(&frame.rgb);
    bytes
}
