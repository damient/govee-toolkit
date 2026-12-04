//! The scene library that the cloud serves per model. [`fetch`] caches it,
//! so a scene goes out over any mode with no network call at send time. No
//! scene ships with this crate.

mod cache;
mod error;
#[cfg(feature = "cloud")]
mod fetch;
mod icon;
mod library;

pub use cache::{fetched_at, load, store};
pub use error::Error;
#[cfg(feature = "cloud")]
pub use fetch::{fetch, fetch_icon};
pub use icon::{cached_icon, icon_url, image_type};
pub use library::{Scene, find, parse};
