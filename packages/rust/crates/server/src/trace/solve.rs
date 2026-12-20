use serde::{Deserialize, Serialize};

use super::camera::{Anchor, Camera, Eye, Seen};

#[derive(Debug, Deserialize)]
pub(crate) struct Ask {
    /// In pixels.
    pub(crate) size: [f64; 2],
    pub(crate) focal_35mm: f64,
    pub(crate) camera: Eye,
    /// Four or more fit the pose.
    #[serde(default)]
    pub(crate) anchors: Vec<Anchor>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Trace {
    pub(crate) camera: Seen,
    pub(crate) focal_35mm: f64,
    pub(crate) error_px: f64,
}

impl Ask {
    fn check(&self) -> Result<(), &'static str> {
        let finite = |v: &[f64]| v.iter().all(|x| x.is_finite());
        if !finite(&self.size) || self.size.iter().any(|x| *x < 16.0) {
            return Err("`size` must be 16 pixels or more");
        }
        if !(5.0..=300.0).contains(&self.focal_35mm) {
            return Err("`focal_35mm` must be 5 to 300");
        }
        let c = &self.camera;
        if !finite(&c.eye) || !finite(&c.forward) || c.forward.iter().all(|x| *x == 0.0) {
            return Err("`camera` must have an eye and a forward direction");
        }
        if !self
            .anchors
            .iter()
            .all(|a| finite(&a.room) && finite(&a.px))
        {
            return Err("a point must be numbers");
        }
        Ok(())
    }
}

pub(crate) fn solve(ask: &Ask) -> Result<Trace, &'static str> {
    ask.check()?;
    let camera = Camera::new(&ask.camera, ask.size, ask.focal_35mm).fit(&ask.anchors);
    Ok(Trace {
        camera: camera.seen(),
        error_px: camera.error(&ask.anchors),
        focal_35mm: camera.focal_35mm(),
    })
}
