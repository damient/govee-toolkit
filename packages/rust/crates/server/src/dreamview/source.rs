//! The screen and the sound that `DreamView` reads, behind [`Sources`]. The
//! types copy the shape of the capture crate, so that one adapter plugs it in.

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// The count of the audio bands, from 30 Hz to 16 kHz.
pub(crate) const BANDS: usize = 48;
/// The count of the frequency ranges of the beats, from 20 Hz to 5 kHz.
pub(crate) const RANGES: usize = 5;

/// The state of one permission of the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Access {
    Granted,
    Denied,
    Undetermined,
    /// The system asks for no permission.
    NotRequired,
}

/// The permissions of `POST /api/dreamview/permissions/request`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Permission {
    Screen,
    Microphone,
    SystemAudio,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Display {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) primary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct AudioDevice {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) default: bool,
}

/// The type of the capture crate, so that a frame goes through uncopied.
#[cfg(feature = "capture")]
pub(crate) use govee_capture::Image;

/// RGB8, row-major.
#[cfg(not(feature = "capture"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Image {
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) rgb: Vec<u8>,
}

#[derive(Debug, Clone)]
pub(crate) struct Frame {
    /// Grows only when the image changes.
    pub(crate) seq: u64,
    pub(crate) image: Arc<Image>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Analysis {
    pub(crate) seq: u64,
    /// 0 to 1, on a log scale from 30 Hz to 16 kHz.
    pub(crate) bands: [f32; BANDS],
    /// 0 to 1.
    pub(crate) level: f32,
    /// 0 to 1 in steps of 0.1, each against its last 200 ms.
    pub(crate) ranges: [f32; RANGES],
    /// The count of beats since the start of the capture.
    pub(crate) beats: u64,
    /// The energy of the last beat, 0 to 1 in steps of 0.1.
    pub(crate) energy: f32,
}

impl Default for Analysis {
    fn default() -> Self {
        Self {
            seq: 0,
            bands: [0.0; BANDS],
            level: 0.0,
            ranges: [0.0; RANGES],
            beats: 0,
            energy: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code, reason = "the capture adapter builds each kind")]
pub(crate) enum FaultKind {
    Unsupported,
    Permission,
    NoDevice,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CaptureError {
    pub(crate) kind: FaultKind,
    pub(crate) message: String,
}

impl CaptureError {
    pub(crate) fn new(kind: FaultKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The `code` of `Status.fault`.
    pub(crate) fn code(&self) -> &'static str {
        match self.kind {
            FaultKind::Unsupported => "unsupported",
            FaultKind::Permission => "permission",
            FaultKind::NoDevice => "no_device",
            FaultKind::Failed => "capture",
        }
    }
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScreenOptions {
    /// `None` is the main display.
    pub(crate) display: Option<String>,
    /// 64 to 512 pixels. The height keeps the ratio of the display.
    pub(crate) width: u32,
    pub(crate) fps: u32,
}

/// `None` is the default device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AudioSource {
    Output(Option<String>),
    Input(Option<String>),
}

/// A screen capture that runs. A drop stops it.
pub(crate) trait ScreenFeed: Send + Sync {
    fn latest(&self) -> Option<Frame>;
    fn fault(&self) -> Option<CaptureError>;
}

/// An audio capture that runs. A drop stops it.
pub(crate) trait AudioFeed: Send + Sync {
    fn latest(&self) -> Analysis;
    fn fault(&self) -> Option<CaptureError>;
}

/// The capture of the system. A `request_*` call can block until the user
/// answers the dialog of the system: call it from a blocking task.
pub(crate) trait Sources: Send + Sync + fmt::Debug {
    /// Whether the session of the user is locked. The screen mode shows
    /// black then.
    fn session_locked(&self) -> bool {
        false
    }
    fn screen_access(&self) -> Access;
    fn request_screen_access(&self) -> Access;
    fn microphone_access(&self) -> Access;
    fn request_microphone_access(&self) -> Access;
    fn system_audio_access(&self) -> Access;
    fn request_system_audio_access(&self) -> Access;
    fn displays(&self) -> Result<Vec<Display>, CaptureError>;
    fn outputs(&self) -> Result<Vec<AudioDevice>, CaptureError>;
    fn inputs(&self) -> Result<Vec<AudioDevice>, CaptureError>;
    fn start_screen(&self, options: ScreenOptions) -> Result<Box<dyn ScreenFeed>, CaptureError>;
    fn start_audio(&self, source: AudioSource) -> Result<Box<dyn AudioFeed>, CaptureError>;
}

/// The capture of this computer, or `Absent` in a build without the
/// `capture` feature.
pub(crate) fn system() -> Arc<dyn Sources> {
    #[cfg(feature = "capture")]
    return Arc::new(super::capture::System);
    #[cfg(not(feature = "capture"))]
    Arc::new(Absent)
}

/// A build with no capture: every start fails with `unsupported`.
#[cfg(not(feature = "capture"))]
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Absent;

#[cfg(not(feature = "capture"))]
fn absent() -> CaptureError {
    CaptureError::new(
        FaultKind::Unsupported,
        "this build of the server has no screen or audio capture",
    )
}

#[cfg(not(feature = "capture"))]
impl Sources for Absent {
    fn screen_access(&self) -> Access {
        Access::NotRequired
    }

    fn request_screen_access(&self) -> Access {
        Access::NotRequired
    }

    fn microphone_access(&self) -> Access {
        Access::NotRequired
    }

    fn request_microphone_access(&self) -> Access {
        Access::NotRequired
    }

    fn system_audio_access(&self) -> Access {
        Access::NotRequired
    }

    fn request_system_audio_access(&self) -> Access {
        Access::NotRequired
    }

    fn displays(&self) -> Result<Vec<Display>, CaptureError> {
        Err(absent())
    }

    fn outputs(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Err(absent())
    }

    fn inputs(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Err(absent())
    }

    fn start_screen(&self, _: ScreenOptions) -> Result<Box<dyn ScreenFeed>, CaptureError> {
        Err(absent())
    }

    fn start_audio(&self, _: AudioSource) -> Result<Box<dyn AudioFeed>, CaptureError> {
        Err(absent())
    }
}
