//! From the corners that the user places on the photo to the pose of the photo.

use serde::{Deserialize, Serialize};

use super::camera::{Anchor, Camera, Eye, Seen};

#[derive(Debug, Deserialize)]
pub(crate) struct Ask {
    /// The width and the height of the photo, in pixels.
    pub(crate) size: [f64; 2],
    pub(crate) focal_35mm: f64,
    /// Where the photo was taken from: the camera block of the room.
    pub(crate) camera: Eye,
    /// Points of the room that the user placed on the photo. Four or more fit
    /// the pose of the camera.
    #[serde(default)]
    pub(crate) anchors: Vec<Anchor>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Trace {
    /// The pose, for the drawing of the room on the photo and the rays of the
    /// clicks.
    pub(crate) camera: Seen,
    /// The focal length that the fit found, as a 35 mm equivalent.
    pub(crate) focal_35mm: f64,
    /// The root mean square distance between the anchors and their room points,
    /// in pixels.
    pub(crate) error_px: f64,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fail {
    Invalid(&'static str),
}

impl Ask {
    fn check(&self) -> Result<(), Fail> {
        let finite = |v: &[f64]| v.iter().all(|x| x.is_finite());
        if !finite(&self.size) || self.size.iter().any(|x| *x < 16.0) {
            return Err(Fail::Invalid("`size` must be 16 pixels or more"));
        }
        if !(5.0..=300.0).contains(&self.focal_35mm) {
            return Err(Fail::Invalid("`focal_35mm` must be 5 to 300"));
        }
        let c = &self.camera;
        if !finite(&c.eye) || !finite(&c.forward) || c.forward.iter().all(|x| *x == 0.0) {
            return Err(Fail::Invalid(
                "`camera` must have an eye and a forward direction",
            ));
        }
        if !self
            .anchors
            .iter()
            .all(|a| finite(&a.room) && finite(&a.px))
        {
            return Err(Fail::Invalid("a point must be numbers"));
        }
        Ok(())
    }
}

/// The pose of the photo: see the module doc of [`super`].
pub(crate) fn solve(ask: &Ask) -> Result<Trace, Fail> {
    ask.check()?;
    let camera = Camera::new(&ask.camera, ask.size, ask.focal_35mm).fit(&ask.anchors);
    Ok(Trace {
        camera: camera.seen(),
        error_px: camera.error(&ask.anchors),
        focal_35mm: camera.focal_35mm(),
    })
}
