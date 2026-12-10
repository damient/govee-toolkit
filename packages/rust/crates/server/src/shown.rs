//! What the server last sent to each light. The light answers no read of a
//! drawing, a scene, a music effect or a paint of zones, so a new client reads
//! it here.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use govee_toolkit::DeviceId;
use serde_json::{Map, Value, json};

use crate::change::Zones;
use crate::music::MusicChange;
use crate::studio::Hex;

#[derive(Debug, Clone)]
pub(crate) enum Look {
    Drawing(Arc<[Hex]>),
    /// The name or the code as the client sent it, and the `hue`, 0 for none.
    Scene(String, u16),
    Music(MusicChange),
    /// One color per zone, `None` for a zone that no paint since the last
    /// solid change reached, and the gradient of the last paint.
    Painted(Vec<Option<Hex>>, bool),
}

impl Look {
    /// `before` is the look of the light before the paint: a paint of some
    /// zones keeps the colors of the others.
    pub(crate) fn painted(before: Option<Self>, zones: &Zones, gradient: bool) -> Self {
        let colors = match zones {
            Zones::Every(every) => every.colors.iter().cloned().map(Some).collect(),
            Zones::Listed(listed) => {
                let mut colors = match before {
                    Some(Self::Painted(colors, _)) => colors,
                    _ => Vec::new(),
                };
                for zone in listed.zones.iter().map(|zone| usize::from(*zone)) {
                    if colors.len() <= zone {
                        colors.resize(zone + 1, None);
                    }
                    if let Some(slot) = colors.get_mut(zone) {
                        *slot = Some(listed.color.clone());
                    }
                }
                colors
            }
        };
        Self::Painted(colors, gradient)
    }

    pub(crate) fn fields(look: Option<&Self>, fields: &mut Map<String, Value>) {
        let (drawing, scene, hue, music, change, zones) = match look {
            Some(Self::Drawing(colors)) => (json!(&colors[..]), None, None, None, None, None),
            Some(Self::Scene(scene, hue)) => (
                Value::Null,
                Some(json!(scene)),
                Some(json!(hue)),
                None,
                None,
                None,
            ),
            Some(Self::Music(music)) => (
                Value::Null,
                None,
                None,
                Some(json!(music.effect)),
                Some(json!(music)),
                None,
            ),
            Some(Self::Painted(colors, gradient)) => (
                Value::Null,
                None,
                None,
                None,
                None,
                Some(json!({ "colors": colors, "gradient": gradient })),
            ),
            None => (Value::Null, None, None, None, None, None),
        };
        fields.insert("drawing".to_owned(), drawing);
        fields.insert("scene".to_owned(), scene.unwrap_or(Value::Null));
        fields.insert("hue".to_owned(), hue.unwrap_or(Value::Null));
        fields.insert("music".to_owned(), music.unwrap_or(Value::Null));
        fields.insert("music_change".to_owned(), change.unwrap_or(Value::Null));
        fields.insert("zones".to_owned(), zones.unwrap_or(Value::Null));
    }
}

/// Lost when the server stops, and stale after another controller changes
/// the light.
#[derive(Debug, Default)]
pub(crate) struct Shown(Mutex<HashMap<DeviceId, Look>>);

impl Shown {
    pub(crate) fn set(&self, id: &DeviceId, look: Look) {
        self.lock().insert(id.clone(), look);
    }

    pub(crate) fn clear(&self, id: &DeviceId) {
        self.lock().remove(id);
    }

    pub(crate) fn get(&self, id: &DeviceId) -> Option<Look> {
        self.lock().get(id).cloned()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<DeviceId, Look>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;

    fn fields(look: &Look) -> Map<String, Value> {
        let mut fields = Map::new();
        Look::fields(Some(look), &mut fields);
        fields
    }

    #[test]
    fn the_hue_follows_the_scene_and_nothing_else() {
        let scene = fields(&Look::Scene("2867".to_owned(), 120));
        assert_eq!(scene["hue"], json!(120));
        assert_eq!(scene["scene"], json!("2867"));
        let music: MusicChange =
            serde_json::from_value(json!({ "effect": 3, "sensitivity": 80 })).unwrap();
        let music = fields(&Look::Music(music));
        assert_eq!(music["hue"], Value::Null);
        assert_eq!(music["music"], json!(3));
        assert_eq!(
            music["music_change"],
            json!({ "effect": 3, "sensitivity": 80 })
        );
    }

    #[test]
    fn a_paint_of_some_zones_keeps_the_others() {
        let zones = |value: Value| -> Zones { serde_json::from_value(value).unwrap() };
        let every = Look::painted(
            None,
            &zones(json!({ "colors": ["#ff0000", "#00ff00", "#0000ff"] })),
            true,
        );
        let some = Look::painted(
            Some(every),
            &zones(json!({ "zones": [1], "color": "#ffffff" })),
            false,
        );
        assert_eq!(
            fields(&some)["zones"],
            json!({ "colors": ["#ff0000", "#ffffff", "#0000ff"], "gradient": false })
        );
        let first = Look::painted(
            None,
            &zones(json!({ "zones": [2], "color": "#ffffff" })),
            false,
        );
        assert_eq!(
            fields(&first)["zones"]["colors"],
            json!([null, null, "#ffffff"])
        );
    }
}
