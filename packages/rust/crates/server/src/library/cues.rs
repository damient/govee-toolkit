//! The checks of a `cues` scene that read the room and the device files:
//! each light of `only` is in the room and takes the values of the cue.

use std::collections::BTreeMap;

use govee_toolkit::{DeviceId, Supported};

use super::{Failure, Library, Place};
use crate::devices::MODE;
use crate::facts;
use crate::stage::{Mode, Scene};

impl Library {
    /// [`fit`] against the room of `scene` and the duration of its track.
    pub(crate) fn fit_cues(&self, place: &Place, scene: &Scene) -> Result<(), Failure> {
        if scene.mode != Mode::Cues {
            return Ok(());
        }
        let duration = match place {
            Place::Track(id) => Some(self.track(id)?.1.duration),
            Place::Free => scene.duration,
        };
        let devices = self.rooms.get().devices(&scene.room).unwrap_or_default();
        let skus = facts::skus(self.folder.storage());
        fit(scene, &devices, &skus, duration).map_err(Failure::Invalid)
    }

    /// Refuses a write that changes the mode of scene `id`. A scene that
    /// does not load takes any mode.
    pub(crate) fn same_mode(&self, place: &Place, id: &str, scene: &Scene) -> Result<(), Failure> {
        match self.scene(place, id) {
            Ok(old) if old.mode != scene.mode => Err(Failure::Conflict(
                "mode: the mode of a scene is fixed at its creation".to_owned(),
            )),
            _ => Ok(()),
        }
    }
}

/// `devices` are the lights of the room, `skus` the SKUs of
/// `config.yaml`, `duration` the duration of the track. A light with no
/// known SKU passes: the player reports what it refuses.
///
/// # Errors
///
/// The first problem, as `<path>: <message>`.
pub(crate) fn fit(
    scene: &Scene,
    devices: &[DeviceId],
    skus: &BTreeMap<DeviceId, String>,
    duration: Option<f64>,
) -> Result<(), String> {
    if scene.mode != Mode::Cues {
        return Ok(());
    }
    for (i, cue) in scene.cues.iter().enumerate() {
        if let Some(end) = duration
            && cue.at > end
        {
            return Err(format!(
                "cues[{i}].at: must be from 0 to the duration, {end}"
            ));
        }
        let targets: Vec<DeviceId> = match &cue.only {
            Some(only) => only.iter().map(DeviceId::new).collect(),
            None => devices.to_vec(),
        };
        for id in &targets {
            if !devices.contains(id) {
                return Err(format!("cues[{i}].only: {id} is not a light of the room"));
            }
            let Some(file) = skus.get(id).and_then(|sku| facts::device(sku)) else {
                continue;
            };
            if let Some((key, reason)) = cue.set.unsupported(&Supported::of(file, MODE)) {
                return Err(format!("cues[{i}].set.{key}: {reason} on {id}"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use serde_json::json;

    use super::*;

    #[test]
    fn a_cue_fits_the_lights_of_the_room() {
        let scene: Scene = serde_json::from_value(json!({ "version": 1, "room": "r",
            "mode": "cues", "cues": [
                { "id": "a", "at": 1, "set": { "color": "#ffffff" } },
                { "id": "b", "at": 2, "only": ["BB"], "set": { "draw": ["#ffffff"] } },
            ] }))
        .unwrap();
        let bulb = DeviceId::new("AA");
        let skus = [(bulb.clone(), "H6008".to_owned())].into();
        let both = [bulb.clone(), DeviceId::new("BB")];
        assert_eq!(fit(&scene, &both, &skus, Some(9.0)), Ok(()));
        let short = fit(&scene, &both, &skus, Some(1.5)).unwrap_err();
        assert!(short.starts_with("cues[1].at"), "{short}");
        let away = fit(&scene, std::slice::from_ref(&bulb), &skus, None).unwrap_err();
        assert!(away.starts_with("cues[1].only"), "{away}");
        let mut drawn = scene.clone();
        drawn.cues.truncate(1);
        drawn.cues[0].set.draw = drawn.cues[0].set.color.take().map(|c| vec![c]);
        let refused = fit(&drawn, &[bulb], &skus, None).unwrap_err();
        assert!(refused.starts_with("cues[0].set.draw"), "{refused}");
    }
}
