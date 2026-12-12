//! Screen and audio capture for the `DreamView` page of Studio.
//!
//! [`ScreenCapture`] keeps a small copy of one display, and [`AudioCapture`]
//! keeps an analysis of one sound source. Each runs on threads of its own, and
//! a reader takes the newest result at its own rate. Neither blocks the reader.
//!
//! | | Windows | macOS | Linux |
//! | --- | --- | --- | --- |
//! | Screen | DXGI Desktop Duplication | `ScreenCaptureKit` | [`ErrorKind::Unsupported`] |
//! | Microphone | WASAPI | Core Audio | ALSA |
//! | System audio | WASAPI loopback | `ScreenCaptureKit` | [`ErrorKind::Unsupported`] |
//!
//! On macOS, the screen and the system audio need the Screen Recording
//! permission, and a microphone needs the Microphone permission: see
//! [`screen_access`] and [`microphone_access`].

mod access;
mod audio;
mod screen;
mod session;

pub use access::{
    Access, microphone_access, request_microphone_access, request_screen_access,
    request_system_audio_access, screen_access, system_audio_access,
};
pub use audio::{Analysis, AudioCapture, AudioDevice, AudioSource, BANDS, RANGES, inputs, outputs};
pub use screen::{Display, Frame, Image, ScreenCapture, ScreenOptions, displays};
pub use session::session_locked;

/// What kind of fault stopped a capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// This platform does not implement the capture.
    Unsupported,
    /// The user did not give the permission that the capture needs.
    Permission,
    /// The display or the sound device does not exist, or went away.
    NoDevice,
    /// Any other fault. The message holds what the system answered.
    Failed,
}

/// A fault of a capture, with the text that the system gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureError {
    /// The kind of the fault.
    pub kind: ErrorKind,
    /// What happened, for a log or a "More details" toggle.
    pub message: String,
}

impl CaptureError {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    // By value, so that `map_err(CaptureError::failed)` reads.
    #[allow(clippy::needless_pass_by_value)]
    pub(crate) fn failed(message: impl ToString) -> Self {
        Self::new(ErrorKind::Failed, message.to_string())
    }
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CaptureError {}

/// The result of a call of this crate.
pub type Result<T> = std::result::Result<T, CaptureError>;

/// A value that one thread writes and another reads. A poisoned lock still
/// holds a whole value, because each writer replaces the value in one step.
pub(crate) fn lock<T>(mutex: &std::sync::Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capture_moves_to_another_thread() {
        fn send<T: Send>() {}
        send::<ScreenCapture>();
        send::<AudioCapture>();
        send::<CaptureError>();
    }
}
