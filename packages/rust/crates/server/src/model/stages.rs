use govee_toolkit::DeviceId;
use serde::{Deserialize, Serialize};

use super::finite;
use crate::studio::Hex;

pub(crate) const STAGES_VERSION: &str = "0.1.0";

/// `stages.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stages {
    pub(crate) version: String,
    pub(crate) stages: Vec<Stage>,
}

impl Default for Stages {
    fn default() -> Self {
        Self {
            version: STAGES_VERSION.to_owned(),
            stages: Vec::new(),
        }
    }
}

/// The layout of one room. Metres, from a floor corner, `z` up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Stage {
    /// The room id. A `PUT` takes it from the path.
    #[serde(default)]
    pub(crate) room: String,
    /// Width, depth, height.
    pub(crate) size: [f64; 3],
    #[serde(default)]
    pub(crate) objects: Vec<Object>,
    #[serde(default)]
    pub(crate) lights: Vec<Light>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Object {
    pub(crate) id: String,
    #[serde(default)]
    pub(crate) label: String,
    pub(crate) color: Hex,
    /// The corner nearest to the origin.
    pub(crate) position: [f64; 3],
    pub(crate) size: [f64; 3],
}

/// A lamp, a bulb or a point has `position`. A strip has `path`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Light {
    pub(crate) device: DeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) position: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) up: Option<[f64; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) facing: Option<[f64; 3]>,
    /// The joints of the chain, 25 cm apart. The first joint is segment 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) path: Option<Vec<[f64; 3]>>,
}

impl Stage {
    pub(crate) fn check(&self) -> Result<(), String> {
        if !finite(&self.size) || self.size.iter().any(|v| *v <= 0.0) {
            return Err("the size of the room must be three numbers above 0".to_owned());
        }
        for (i, object) in self.objects.iter().enumerate() {
            if object.id.is_empty() {
                return Err("an object has no id".to_owned());
            }
            if self.objects.iter().take(i).any(|o| o.id == object.id) {
                return Err(format!("two objects have the id `{}`", object.id));
            }
            if !finite(&object.position) || !finite(&object.size) {
                return Err(format!(
                    "`{}` has a position or a size that is not a number",
                    object.id
                ));
            }
            if object.size.iter().any(|v| *v < 0.0) {
                return Err(format!("`{}` has a size below 0", object.id));
            }
        }
        for (i, light) in self.lights.iter().enumerate() {
            let id = &light.device;
            if self.lights.iter().take(i).any(|l| l.device == *id) {
                return Err(format!("the layout places {id} twice"));
            }
            light.check()?;
        }
        Ok(())
    }
}

impl Light {
    fn check(&self) -> Result<(), String> {
        let id = &self.device;
        if id.as_str().is_empty() {
            return Err("a light has a blank device ID".to_owned());
        }
        match (&self.position, &self.path) {
            (Some(_), Some(_)) => return Err(format!("{id} has a position and a path")),
            (None, None) => return Err(format!("{id} has no position and no path")),
            (None, Some(path)) if path.is_empty() => {
                return Err(format!("the path of {id} has no joint"));
            }
            _ => {}
        }
        let points = [self.position, self.up, self.facing]
            .into_iter()
            .flatten()
            .chain(self.path.iter().flatten().copied());
        if points.into_iter().any(|p| !finite(&p)) {
            return Err(format!("{id} has a coordinate that is not a number"));
        }
        Ok(())
    }
}
