//! The live edit and the file write of the scene that the player holds.

use serde_json::Value;

use super::{Player, Refused, Status, describe};
use crate::stage::{Modules, Scene};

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

    /// A held scene that moved to another room plays on until the next load.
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

    /// Renders the effects of `modules` from now. Writes nothing.
    pub(crate) fn modules(&self, modules: &Modules) {
        let mut inner = self.inner();
        let playing = inner.status == Status::Playing;
        let Some(session) = inner.session.as_mut() else {
            return;
        };
        if session.modules(modules) && !playing {
            let frame = session.frame();
            self.send(&frame);
        }
    }
}
