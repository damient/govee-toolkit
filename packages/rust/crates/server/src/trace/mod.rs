//! The trace of a strip from one photo of the lit light. Studio paints LED
//! `k` in the hue of [`hue`], so the hue of a lit spot on the photo gives its
//! place along the light. The photo is taken from a camera block of the
//! stage, and points of the room that the user places on it fit the pose. The
//! ray through each LED meets the floor, a wall or a block: that is its
//! point. Nothing is written to disk: the photo stays in memory for one
//! request.

// Pixel coordinates and counts stay far below 2^52. The math keeps its usual one-letter names.
#![allow(clippy::cast_precision_loss, clippy::many_single_char_names)]

mod camera;
mod detect;
mod geom;
mod room;
mod routes;
mod shape;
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

/// A spot on a photo: `x` and `y` in pixels from the top left corner, and `t`,
/// the place along the light: 0 at the controller, 1 at the far end.
pub(crate) type Mark = [f64; 3];
