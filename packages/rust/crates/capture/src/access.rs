//! The permissions that a capture needs. Only macOS asks the user.

/// The state of one permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// The user gave the permission.
    Granted,
    /// The user refused the permission, or a policy blocks it. Only the
    /// system settings can change it now.
    Denied,
    /// The user did not answer yet. A request shows the prompt.
    Undetermined,
    /// This platform asks for no permission.
    NotRequired,
}

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub use macos::{
    microphone_access, request_microphone_access, request_screen_access, screen_access,
};

/// The Screen Recording permission, which the screen capture needs.
///
/// macOS tells only whether the permission is given. A refusal and no answer
/// both give [`Access::Undetermined`].
#[cfg(not(target_os = "macos"))]
#[must_use]
pub fn screen_access() -> Access {
    Access::NotRequired
}

/// Show the prompt of the Screen Recording permission, once per app.
///
/// On macOS it does not wait for the answer. A permission that the user gives
/// takes effect at the next start of the process.
#[cfg(not(target_os = "macos"))]
#[must_use]
pub fn request_screen_access() -> Access {
    Access::NotRequired
}

/// The Microphone permission, which the capture of an input needs.
#[cfg(not(target_os = "macos"))]
#[must_use]
pub fn microphone_access() -> Access {
    Access::NotRequired
}

/// Show the prompt of the Microphone permission, and wait for the answer.
#[cfg(not(target_os = "macos"))]
#[must_use]
pub fn request_microphone_access() -> Access {
    Access::NotRequired
}

/// The permission that the capture of an output needs.
///
/// On macOS the system audio comes from `ScreenCaptureKit`, so it is the
/// Screen Recording permission: the same answer as [`screen_access`].
#[must_use]
pub fn system_audio_access() -> Access {
    screen_access()
}

/// Show the prompt of the permission that the capture of an output needs:
/// the same prompt as [`request_screen_access`].
#[must_use]
pub fn request_system_audio_access() -> Access {
    request_screen_access()
}
