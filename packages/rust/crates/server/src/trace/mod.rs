//! The trace of a strip from a photo of the light lit with the hue scale of
//! [`hue`]. The server fits the pose from the points that the user places, and
//! Studio casts the marks into the room. The server never receives the photo.

// Pixel coordinates and counts stay far below 2^52. The math keeps its usual one-letter names.
#![allow(clippy::cast_precision_loss, clippy::many_single_char_names)]

mod camera;
mod geom;
mod routes;
mod solve;
#[cfg(test)]
mod tests;

pub(crate) use routes::routes;

/// In degrees, short of 360 so that the two ends of the light differ.
const LAST_HUE: f64 = 300.0;

/// In degrees. One zone is red.
pub(crate) fn hue(k: u32, zones: u32) -> f64 {
    if zones < 2 {
        return 0.0;
    }
    LAST_HUE * f64::from(k) / f64::from(zones - 1)
}
