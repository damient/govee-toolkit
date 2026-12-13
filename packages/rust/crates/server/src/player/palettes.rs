//! The colors that the `cues` preview paints for a scene of the device: the
//! palette of its parameters, turned by the `hue` of the cue. The firmware
//! animates the scene, and the preview shows the colors only.

use std::collections::BTreeMap;
use std::sync::Arc;

use govee_toolkit::codec::Device;
use govee_toolkit::{Scene, scene_tones, scenes};

use crate::devices::MODE;
use crate::stage::Cue;

/// The cached scene library of the model of one light.
#[derive(Debug, Clone)]
pub(crate) struct SceneLibrary {
    pub(crate) sku: String,
    pub(crate) device: &'static Device,
    pub(crate) scenes: Vec<Scene>,
}

impl SceneLibrary {
    /// `None` for a model with no cached library: the preview reads no network.
    pub(crate) fn cached(sku: &str, device: &'static Device) -> Option<Self> {
        let scenes = scenes::load(sku).ok()?;
        Some(Self {
            sku: sku.to_owned(),
            device,
            scenes,
        })
    }

    /// `None` for a scene that the library does not name once, and for
    /// parameters with no palette (a scene that the firmware stores).
    pub(crate) fn palette(&self, query: &str, hue: u16) -> Option<Vec<[u8; 3]>> {
        palette(&self.sku, self.device, &self.scenes, query, hue)
    }
}

/// The colors of the scene `query` of a library, turned by `hue`.
pub(crate) fn palette(
    sku: &str,
    device: &Device,
    library: &[Scene],
    query: &str,
    hue: u16,
) -> Option<Vec<[u8; 3]>> {
    let scene = scenes::find(sku, library, query).ok()?;
    scene_tones(device, MODE, scene)
        .into_iter()
        .find(|tone| tone.hue == hue)
        .map(|tone| tone.colors)
}

/// The scene and the hue, as a cue gives them.
type Key = (String, Option<u16>);

/// By device id.
#[derive(Debug, Clone, Default)]
pub(crate) struct Palettes(BTreeMap<String, BTreeMap<Key, Vec<[u8; 3]>>>);

impl Palettes {
    /// Resolve each scene of `cues` once. Build it again after a live edit.
    pub(crate) fn new(cues: &[Cue], libraries: &BTreeMap<String, Arc<SceneLibrary>>) -> Self {
        let mut map: BTreeMap<String, BTreeMap<_, _>> = BTreeMap::new();
        for cue in cues {
            let Some(scene) = &cue.set.scene else {
                continue;
            };
            for (device, library) in libraries.iter().filter(|(id, _)| cue.sets(id)) {
                let key = (scene.clone(), cue.set.hue);
                let held = map.entry(device.clone()).or_default();
                if held.contains_key(&key) {
                    continue;
                }
                if let Some(colors) = library.palette(scene, cue.set.hue.unwrap_or(0)) {
                    held.insert(key, colors);
                }
            }
        }
        Self(map)
    }

    pub(crate) fn get(&self, device: &str, scene: &str, hue: Option<u16>) -> Option<&[[u8; 3]]> {
        self.0
            .get(device)?
            .get(&(scene.to_owned(), hue))
            .map(Vec::as_slice)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Arc;

    use serde_json::json;

    use super::{Palettes, SceneLibrary};
    use crate::stage::Cue;

    /// Type 2: one effect with no brightness entry, then red and blue. The
    /// parameters are ours.
    const LIBRARY: &str = r#"{"data":{"categories":[{"categoryName":"Test","scenes":[
      {"sceneName":"Duo","lightEffects":[{"sceneCode":7,"sceneType":2,"scenceParam":"ARcAAAAAAAAAAAAC/wAAAAD/AAAAAAAAAA==","specialEffect":[]}]},
      {"sceneName":"Kept","lightEffects":[{"sceneCode":8,"sceneType":0,"scenceParam":"","specialEffect":[]}]}]}]}}"#;

    fn libraries() -> BTreeMap<String, Arc<SceneLibrary>> {
        let library = SceneLibrary {
            sku: "H61A0".to_owned(),
            device: crate::facts::device("H61A0").unwrap(),
            scenes: govee_toolkit::scenes::parse("H61A0", LIBRARY, Path::new("test")).unwrap(),
        };
        [("AA".to_owned(), Arc::new(library))].into()
    }

    fn cue(id: &str, set: &serde_json::Value) -> Cue {
        serde_json::from_value(json!({ "id": id, "at": 0, "set": set })).unwrap()
    }

    #[test]
    fn a_scene_gives_its_palette_turned_by_the_hue() {
        let cues = [
            cue("a", &json!({ "scene": "Duo" })),
            cue("b", &json!({ "scene": "7", "hue": 120 })),
            cue("c", &json!({ "scene": "Kept" })),
            cue("d", &json!({ "scene": "Nowhere" })),
        ];
        let palettes = Palettes::new(&cues, &libraries());
        let red_blue: &[[u8; 3]] = &[[255, 0, 0], [0, 0, 255]];
        assert_eq!(palettes.get("AA", "Duo", None), Some(red_blue));
        let green_red: &[[u8; 3]] = &[[0, 255, 0], [255, 0, 0]];
        assert_eq!(palettes.get("AA", "7", Some(120)), Some(green_red));
        assert_eq!(palettes.get("AA", "Kept", None), None);
        assert_eq!(palettes.get("AA", "Nowhere", None), None);
        assert_eq!(palettes.get("BB", "Duo", None), None);
    }
}
