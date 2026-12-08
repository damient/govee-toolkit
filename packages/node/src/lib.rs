//! The Node.js binding over `govee-toolkit`.
//!
//! Nothing here is protocol logic: it reads JavaScript values, calls the core
//! and hands back what the core answered.
//!
//! The two allows below are what the napi macro accepts, not a choice made
//! here: an argument arrives as an owned `String`, and the environment by
//! reference.
#![allow(clippy::needless_pass_by_value, clippy::trivially_copy_pass_by_ref)]

mod apply;
mod catalog;
mod config;
mod conv;
mod device;
mod devices;
mod errors;
mod events;
mod govee;
mod installed;
mod promise;
mod scenes;
mod stream;
mod types;
mod verbs;

pub use installed::{catalog_status, reset_catalog, update_catalog};
use napi_derive::napi;
pub use scenes::{Scene, fetch_scenes, load_scenes};

/// The version of this binding.
#[napi]
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The version of the core this binding was built from.
#[napi]
pub const CORE_VERSION: &str = govee_toolkit::VERSION;

/// Every mode name the core knows. A build carries a transport for those its
/// features name. `Govee.modes()` answers which.
#[napi]
#[must_use]
pub fn modes() -> Vec<&'static str> {
    govee_toolkit::Mode::NAMES.to_vec()
}

/// The warning for the deprecated configuration folder, or `null`.
#[napi]
#[must_use]
pub fn legacy_warning() -> Option<String> {
    govee_toolkit::paths::legacy_warning()
}

/// Every support level a device file gives a mode.
#[napi]
#[must_use]
pub fn support_levels() -> Vec<String> {
    govee_toolkit::codec::Support::ALL
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// Every DMX personality the bridge knows.
#[napi]
#[must_use]
pub fn personalities() -> Vec<&'static str> {
    govee_toolkit::profile::Personality::ALL
        .iter()
        .map(|personality| personality.as_str())
        .collect()
}
