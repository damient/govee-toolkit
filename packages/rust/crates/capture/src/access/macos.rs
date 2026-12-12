//! The permissions of macOS: Screen Recording through Core Graphics, and the
//! Microphone through `AVCaptureDevice`. Each call crosses the FFI boundary.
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

/// How long [`request_microphone_access`] waits for the user. The prompt
/// stays on the screen after this time, and a later call reads the answer.
const ANSWER: Duration = Duration::from_secs(120);

/// The Screen Recording permission, which the screen capture and the system
/// audio need.
///
/// macOS tells only whether the permission is given: a refusal and no answer
/// both give [`Access::Undetermined`].
#[must_use]
pub fn screen_access() -> Access {
    // SAFETY: the function takes no argument and only reads the permission
    // database of the process.
    if unsafe { CGPreflightScreenCaptureAccess() } {
        Access::Granted
    } else {
        Access::Undetermined
    }
}

/// Show the prompt of the Screen Recording permission.
///
/// macOS shows the prompt once per app and does not wait for the answer, so
/// this gives [`Access::Denied`] until the user gives the permission in the
/// system settings. A permission that the user gives takes effect at the next
/// start of the process.
#[must_use]
pub fn request_screen_access() -> Access {
    // SAFETY: the function takes no argument. It shows the system prompt and
    // returns at once.
    if unsafe { CGRequestScreenCaptureAccess() } {
        Access::Granted
    } else {
        Access::Denied
    }
}

/// The Microphone permission, which the capture of an input needs.
#[must_use]
pub fn microphone_access() -> Access {
    // SAFETY: `AVMediaTypeAudio` is a constant of AVFoundation, and the class
    // method only reads the permission database.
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

/// Show the prompt of the Microphone permission, and wait for the answer.
///
/// The prompt shows only while the permission is undetermined. The app must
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
    // SAFETY: the block owns its sender and outlives the call: AVFoundation
    // copies it, and calls it once on a thread of its own.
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
