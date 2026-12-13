/// The state of one permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    /// The user gave the permission.
    Granted,
    /// Refused by the user or a policy. Only the system settings can change it.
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

/// The Screen Recording permission. On macOS a refusal and no answer both give
/// [`Access::Undetermined`].
#[cfg(not(target_os = "macos"))]
#[must_use]
pub fn screen_access() -> Access {
    Access::NotRequired
}

/// On macOS it shows the prompt once per app and does not wait for the answer.
/// A grant takes effect at the next start of the process.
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

/// The permission of an output capture: the answer of [`screen_access`].
#[must_use]
pub fn system_audio_access() -> Access {
    screen_access()
}

/// The same prompt as [`request_screen_access`].
#[must_use]
pub fn request_system_audio_access() -> Access {
    request_screen_access()
}
