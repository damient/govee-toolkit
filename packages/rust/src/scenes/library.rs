use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};

use super::Error;

/// One scene that a model plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Scene {
    /// The library's name, plus the effect's letter: `Aurora A`.
    pub name: String,
    /// The library's category.
    pub category: String,
    /// The code that the device reports back for the scene.
    pub code: u16,
    /// The library's type for the parameters.
    pub scene_type: i64,
    /// Empty for a scene that the firmware stores.
    #[serde(with = "hex")]
    pub param: Vec<u8>,
}

mod hex {
    pub(super) fn serialize<S: serde::Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&crate::codec::hex(bytes))
    }
}

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    #[serde(default)]
    categories: Vec<Category>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Category {
    category_name: String,
    #[serde(default)]
    scenes: Vec<RawScene>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawScene {
    scene_name: String,
    /// The normal, the pressed and the dark icon, in this order.
    #[serde(default)]
    icon_urls: Vec<String>,
    #[serde(default)]
    light_effects: Vec<Effect>,
}

// `scence` is the library's own spelling.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Effect {
    #[serde(default)]
    scence_name: String,
    scene_code: u16,
    scene_type: i64,
    #[serde(default)]
    scence_param: String,
    #[serde(default, rename = "specialEffect")]
    specials: Vec<Special>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Special {
    #[serde(default)]
    scence_param: String,
    #[serde(default)]
    support_sku: Vec<String>,
}

/// Read a library answer for `sku`. Parameters that an effect gives `sku`
/// alone replace the shared ones.
///
/// # Errors
///
/// [`Error::Unreadable`], which names `path`, if the text is not a library
/// answer or a parameter is not base64.
pub fn parse(sku: &str, text: &str, path: &std::path::Path) -> Result<Vec<Scene>, Error> {
    let unreadable = |reason: String| Error::Unreadable {
        path: path.to_owned(),
        reason,
    };
    let answer: Answer = serde_json::from_str(text).map_err(|e| unreadable(e.to_string()))?;
    let mut scenes = Vec::new();
    for category in answer.data.categories {
        for raw in category.scenes {
            let variants = raw.light_effects.len();
            for (i, effect) in raw.light_effects.into_iter().enumerate() {
                let own = effect
                    .specials
                    .iter()
                    .find(|s| s.support_sku.iter().any(|k| k == sku));
                let encoded = own.map_or(&effect.scence_param, |s| &s.scence_param);
                let param = STANDARD
                    .decode(encoded)
                    .map_err(|e| unreadable(format!("`{}`: {e}", raw.scene_name)))?;
                scenes.push(Scene {
                    name: variant_name(&raw.scene_name, &effect.scence_name, i, variants),
                    category: category.category_name.clone(),
                    code: effect.scene_code,
                    scene_type: effect.scene_type,
                    param,
                });
            }
        }
    }
    Ok(scenes)
}

/// The address of the icon of each code of the library in `text`: the dark
/// icon, or the normal one when the scene has no dark icon. A scene with no
/// icon is left out.
pub(super) fn icons(text: &str, path: &std::path::Path) -> Result<Vec<(u16, String)>, Error> {
    let answer: Answer = serde_json::from_str(text).map_err(|e| Error::Unreadable {
        path: path.to_owned(),
        reason: e.to_string(),
    })?;
    let mut icons = Vec::new();
    for raw in answer.data.categories.into_iter().flat_map(|c| c.scenes) {
        let pick = [raw.icon_urls.get(2), raw.icon_urls.first()]
            .into_iter()
            .flatten()
            .find(|url| !url.is_empty());
        if let Some(url) = pick {
            icons.extend(
                raw.light_effects
                    .iter()
                    .map(|e| (e.scene_code, url.clone())),
            );
        }
    }
    Ok(icons)
}

fn variant_name(scene: &str, letter: &str, index: usize, variants: usize) -> String {
    if variants < 2 {
        return scene.to_owned();
    }
    if letter.is_empty() {
        return format!("{scene} {}", index + 1);
    }
    format!("{scene} {letter}")
}

/// The scene that `query` names: a code, a full name, or the name that the
/// variants of one scene share. Names compare without case.
///
/// # Errors
///
/// [`Error::Unknown`] if nothing matches, and [`Error::Ambiguous`] if more
/// than one scene does.
pub fn find<'a>(sku: &str, scenes: &'a [Scene], query: &str) -> Result<&'a Scene, Error> {
    let query = query.trim();
    let matches: Vec<&Scene> = if let Ok(code) = query.parse::<u16>() {
        scenes.iter().filter(|s| s.code == code).collect()
    } else {
        let exact: Vec<&Scene> = scenes
            .iter()
            .filter(|s| s.name.eq_ignore_ascii_case(query))
            .collect();
        if exact.is_empty() {
            scenes
                .iter()
                .filter(|s| shares_name(&s.name, query))
                .collect()
        } else {
            exact
        }
    };
    match matches.as_slice() {
        [one] => Ok(one),
        [] => Err(Error::Unknown {
            sku: sku.to_owned(),
            query: query.to_owned(),
        }),
        many => Err(Error::Ambiguous {
            sku: sku.to_owned(),
            query: query.to_owned(),
            matches: many
                .iter()
                .map(|s| format!("{} ({}, {})", s.name, s.category, s.code))
                .collect(),
        }),
    }
}

fn shares_name(name: &str, query: &str) -> bool {
    name.rsplit_once(' ')
        .is_some_and(|(base, _)| base.eq_ignore_ascii_case(query))
}

#[cfg(test)]
mod tests;
