use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::store::NAME_MAX;

/// `scenes/<scene id>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Scene {
    pub(crate) version: u32,
    pub(crate) name: String,
    /// The room id. A room that `rooms.json` does not hold is a warning of
    /// Studio, not an error.
    pub(crate) room: String,
    #[serde(default)]
    pub(crate) rows: Vec<Row>,
    #[serde(default)]
    pub(crate) layers: Vec<Layer>,
    #[serde(flatten)]
    pub(crate) rest: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Row {
    pub(crate) id: String,
    #[serde(flatten)]
    pub(crate) rest: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Layer {
    pub(crate) id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) row: Option<String>,
    /// `<module id>/<effect id>`.
    pub(crate) effect: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) from: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) to: Option<f64>,
    #[serde(flatten)]
    pub(crate) rest: Map<String, Value>,
}

impl Scene {
    /// An empty scene of `room`.
    pub(crate) fn new(name: String, room: String) -> Self {
        Self {
            version: 1,
            name,
            room,
            rows: Vec::new(),
            layers: Vec::new(),
            rest: Map::new(),
        }
    }

    pub(crate) fn check(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err(format!(
                "the scene has the version {}, which this server does not read",
                self.version
            ));
        }
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(format!("a scene name has 1 to {NAME_MAX} characters"));
        }
        if self.room.is_empty() {
            return Err("the scene names no room".to_owned());
        }
        for (i, row) in self.rows.iter().enumerate() {
            if row.id.is_empty() || self.rows.iter().take(i).any(|r| r.id == row.id) {
                return Err(format!("the row id `{}` is blank or not unique", row.id));
            }
        }
        for (i, layer) in self.layers.iter().enumerate() {
            if layer.id.is_empty() || self.layers.iter().take(i).any(|l| l.id == layer.id) {
                return Err(format!(
                    "the layer id `{}` is blank or not unique",
                    layer.id
                ));
            }
            self.check_layer(layer)?;
        }
        Ok(())
    }

    fn check_layer(&self, layer: &Layer) -> Result<(), String> {
        let id = &layer.id;
        if let Some(row) = &layer.row
            && !self.rows.is_empty()
            && !self.rows.iter().any(|r| r.id == *row)
        {
            return Err(format!(
                "the layer `{id}` names the row `{row}`, which is not in `rows`"
            ));
        }
        let named = layer
            .effect
            .split_once('/')
            .is_some_and(|(module, effect)| !module.is_empty() && !effect.is_empty());
        if !named {
            return Err(format!("the effect of `{id}` must be `<module>/<effect>`"));
        }
        let from = layer.from.unwrap_or(0.0);
        if !from.is_finite() || from < 0.0 {
            return Err(format!("`from` of `{id}` must be 0 or more"));
        }
        if let Some(to) = layer.to
            && !(to.is_finite() && to > from)
        {
            return Err(format!("`to` of `{id}` must come after `from`"));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use serde_json::json;

    use super::*;

    fn scene(layers: &Value) -> Result<(), String> {
        let value = json!({ "version": 1, "name": "a", "room": "r",
            "rows": [{ "id": "lamp" }], "layers": layers, "master": { "gain": 1 } });
        serde_json::from_value::<Scene>(value).unwrap().check()
    }

    #[test]
    fn a_layer_names_a_row_an_effect_and_a_range() {
        let layer = json!({ "id": "l1", "row": "lamp", "effect": "poc/flame", "from": 1, "to": 2 });
        assert_eq!(scene(&json!([layer])), Ok(()));
        assert!(scene(&json!([layer, layer])).is_err());
        assert!(scene(&json!([{ "id": "l", "row": "x", "effect": "poc/flame" }])).is_err());
        assert!(scene(&json!([{ "id": "l", "effect": "flame" }])).is_err());
        assert!(scene(&json!([{ "id": "l", "effect": "p/f", "from": 3, "to": 2 }])).is_err());
    }

    #[test]
    fn a_key_that_the_type_does_not_name_stays() {
        let value = json!({ "version": 1, "name": "a", "room": "r", "offset_ms": 40,
            "layers": [{ "id": "l", "effect": "p/f", "params": { "by": "bass" } }] });
        let scene: Scene = serde_json::from_value(value.clone()).unwrap();
        let mut back = serde_json::to_value(&scene).unwrap();
        back.as_object_mut().map(|m| m.remove("rows"));
        assert_eq!(back, value);
    }
}
