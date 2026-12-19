//! The trace of a strip from one photo of the lit light. The light shows the
//! hue scale of [`hue`] with a white mark every few LEDs. The photo is taken
//! from a camera block of the stage, and points of the room that the user
//! places on it fit the pose. Studio casts the ray of each mark that the user
//! clicks into the room. The server never receives the photo.

// Pixel coordinates and counts stay far below 2^52. The math keeps its usual one-letter names.
#![allow(clippy::cast_precision_loss, clippy::many_single_char_names)]

mod camera;
mod geom;
mod routes;
mod solve;
#[cfg(test)]
mod tests;

pub(crate) use routes::routes;

/// The last hue of the scale, in degrees. The scale stops short of 360 so that
/// the two ends of the light do not meet on the hue circle.
const LAST_HUE: f64 = 300.0;

/// The hue of zone `k` of `zones`, in degrees. One zone is red.
pub(crate) fn hue(k: u32, zones: u32) -> f64 {
    if zones < 2 {
        return 0.0;
    }
    LAST_HUE * f64::from(k) / f64::from(zones - 1)
}
