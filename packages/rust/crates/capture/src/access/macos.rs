#![allow(unsafe_code)]

use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::runtime::Bool;
use objc2_av_foundation::{AVAuthorizationStatus, AVCaptureDevice, AVMediaTypeAudio};

use super::Access;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    // macOS 10.15 and later.
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
}

/// The prompt stays after this time, and a later call reads the answer.
const ANSWER: Duration = Duration::from_secs(120);

/// macOS tells only whether the permission is given: a refusal and no answer
/// both give [`Access::Undetermined`].
#[must_use]
pub fn screen_access() -> Access {
    // SAFETY: no argument. It only reads the permission database.
    if unsafe { CGPreflightScreenCaptureAccess() } {
        Access::Granted
    } else {
        Access::Undetermined
    }
}

/// macOS shows the prompt once per app and does not wait, so this gives
/// [`Access::Denied`] until the user grants it in the system settings. A grant
/// takes effect at the next start of the process.
#[must_use]
pub fn request_screen_access() -> Access {
    // SAFETY: no argument. It shows the system prompt and returns at once.
    if unsafe { CGRequestScreenCaptureAccess() } {
        Access::Granted
    } else {
        Access::Denied
    }
}

/// The Microphone permission, which the capture of an input needs.
#[must_use]
pub fn microphone_access() -> Access {
    // SAFETY: a constant, and the method only reads the permission database.
    let status = unsafe {
        let Some(audio) = AVMediaTypeAudio else {
            return Access::Undetermined;
        };
        AVCaptureDevice::authorizationStatusForMediaType(audio)
    };
    match status {
        AVAuthorizationStatus::Authorized => Access::Granted,
        AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted => Access::Denied,
        _ => Access::Undetermined,
    }
}

/// Waits for the answer. The prompt shows only while undetermined. The app must
/// declare `NSMicrophoneUsageDescription`, else macOS stops the process.
#[must_use]
pub fn request_microphone_access() -> Access {
    let current = microphone_access();
    if current != Access::Undetermined {
        return current;
    }
    let (sender, answer) = mpsc::channel();
    let handler = RcBlock::new(move |granted: Bool| {
        let _ = sender.send(granted.as_bool());
    });
    // SAFETY: AVFoundation copies the block, which owns its sender.
    unsafe {
        let Some(audio) = AVMediaTypeAudio else {
            return Access::Undetermined;
        };
        AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &handler);
    }
    match answer.recv_timeout(ANSWER) {
        Ok(true) => Access::Granted,
        Ok(false) => Access::Denied,
        Err(_) => microphone_access(),
    }
}
