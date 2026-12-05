//! The changes to the scene that the player holds: the live edit of Stage,
//! and a write of the scene file.

use serde_json::Value;

use super::{Player, Refused, Status, describe};
use crate::stage::Scene;

impl Player {
    /// The live edit: renders `scene` from now, and writes nothing.
    pub(crate) fn scene(&self, scene: Scene) -> Result<Value, Refused> {
        scene.check().map_err(|e| Refused::Invalid(e.to_string()))?;
        let mut inner = self.inner();
        let room = inner.loaded.as_ref().and_then(|l| l.room.clone());
        let playing = inner.status == Status::Playing;
        let session = inner.session.as_mut().ok_or(Refused::NotLoaded)?;
        if room.as_deref() != Some(scene.room.as_str()) {
            return Err(Refused::Invalid(
                "the scene must target the room that is loaded".to_owned(),
            ));
        }
        session.scene(scene).map_err(Refused::Invalid)?;
        if !playing {
            let frame = session.frame();
            self.send(&frame);
        }
        Ok(describe(&inner))
    }

    /// A write of the file of scene `id` of `track` (`None` for a scene with
    /// no track). When the player holds that scene, it renders the new one
    /// from now. A scene that moved to another room keeps the old one until
    /// the next load.
    pub(crate) fn saved(&self, track: Option<&str>, id: &str, scene: &Scene) {
        let held = self
            .inner()
            .loaded
            .as_ref()
            .is_some_and(|l| l.track.as_deref() == track && l.scene.as_deref() == Some(id));
        if held {
            self.scene(scene.clone()).ok();
        }
    }
}
