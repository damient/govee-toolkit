//! From the spots of one photo to a free path in the room.

use serde::{Deserialize, Serialize};

use super::Mark;
use super::camera::{Anchor, Camera, Eye, Seen};
use super::geom::V3;
use super::room::Room;
use super::shape::{chain, length, path, units};

/// The fewest LEDs that make a path.
const MIN_UNITS: usize = 8;

#[derive(Debug, Deserialize)]
pub(crate) struct Ask {
    /// The spots of the photo, as `/trace/detect` gives them.
    pub(crate) spots: Vec<Mark>,
    /// The width and the height of the photo, in pixels.
    pub(crate) size: [f64; 2],
    pub(crate) focal_35mm: f64,
    /// Where the photo was taken from: the camera block of the room.
    pub(crate) camera: Eye,
    /// Points of the room that the user placed on the photo. Four or more fit
    /// the pose of the camera.
    #[serde(default)]
    pub(crate) anchors: Vec<Anchor>,
    pub(crate) room: Room,
    /// The LED count of the light: the spots of one LED make one unit.
    #[serde(default)]
    pub(crate) leds: Option<u32>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Trace {
    /// Empty when too few LEDs meet the stage.
    pub(crate) path: Vec<V3>,
    /// The pose that the path comes from, for the drawing of the room on the
    /// photo.
    pub(crate) camera: Seen,
    /// The root mean square distance between the anchors and their room points,
    /// in pixels.
    /// The focal length that the fit found, as a 35 mm equivalent.
    pub(crate) focal_35mm: f64,
    pub(crate) error_px: f64,
    /// The LEDs on the photo, in their order along the light.
    pub(crate) leds: Vec<Mark>,
    pub(crate) length_m: f64,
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
        let room = &self.room;
        if !finite(&room.size) || room.size.iter().any(|x| *x <= 0.0) {
            return Err(Fail::Invalid("`room.size` must be above 0"));
        }
        if room
            .blocks
            .iter()
            .any(|b| !finite(&b.position) || !finite(&b.size) || b.size.iter().any(|x| *x < 0.0))
        {
            return Err(Fail::Invalid(
                "a block must have a position and a size of 0 or more",
            ));
        }
        let c = &self.camera;
        if !finite(&c.eye) || !finite(&c.forward) || c.forward.iter().all(|x| *x == 0.0) {
            return Err(Fail::Invalid(
                "`camera` must have an eye and a forward direction",
            ));
        }
        if self.leds.is_some_and(|n| n < 2) {
            return Err(Fail::Invalid("`leds` must be 2 or more"));
        }
        let anchors = self
            .anchors
            .iter()
            .all(|a| finite(&a.room) && finite(&a.px));
        if !anchors || self.spots.iter().any(|m| !finite(m)) {
            return Err(Fail::Invalid("a point must be numbers"));
        }
        Ok(())
    }
}

/// The trace of the light: see the module doc of [`super`].
pub(crate) fn solve(ask: &Ask) -> Result<Trace, Fail> {
    ask.check()?;
    let camera = Camera::new(&ask.camera, ask.size, ask.focal_35mm).fit(&ask.anchors);
    let found = chain(units(&ask.spots, ask.leds, &camera, &ask.room));
    let path = if found.len() >= MIN_UNITS {
        path(&found)
    } else {
        Vec::new()
    };
    Ok(Trace {
        length_m: length(&path),
        path,
        camera: camera.seen(),
        error_px: camera.error(&ask.anchors),
        focal_35mm: camera.focal_35mm(),
        leds: found.iter().map(|u| u.px).collect(),
    })
}
