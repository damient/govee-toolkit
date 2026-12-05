//! `features.music` of a light: the effects that its `music` entry plays.

use std::sync::OnceLock;

use govee_toolkit::codec::music::Music;
use govee_toolkit::{MusicSupport, Supported};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::studio::Hex;

/// Above this count of identifiers with no table, the light lists no effect.
const MAX_UNNAMED: i64 = 64;

fn library() -> &'static Music {
    static LIBRARY: OnceLock<Music> = OnceLock::new();
    // `cargo test` reads the embedded files, so the default is never taken.
    LIBRARY.get_or_init(|| Music::embedded().unwrap_or_default())
}

/// `null` without a `music` entry. Each effect carries its code, the id of
/// the library or `null`, and its names by language. A model that no table
/// names gets one effect per identifier of the range, with no id.
pub(crate) fn features(supported: &Supported, sku: &str) -> Value {
    let Some(music) = supported.music else {
        return Value::Null;
    };
    json!({
        "effects": effects(music, sku),
        "sensitivity": music.sensitivity,
        "color": music.color,
    })
}

fn effects(music: MusicSupport, sku: &str) -> Vec<Value> {
    let fits = |code: i64| {
        music
            .effect
            .is_none_or(|[low, high]| (low..=high).contains(&code))
    };
    let library = library();
    if let Some(table) = library.table(sku) {
        return table
            .effects
            .iter()
            .filter(|entry| fits(entry.code))
            .map(|entry| {
                let names = library
                    .effects
                    .get(&entry.effect)
                    .map(|effect| &effect.names);
                json!({ "code": entry.code, "effect": entry.effect, "names": names })
            })
            .collect();
    }
    match music.effect {
        Some([low, high]) if high - low < MAX_UNNAMED => (low..=high)
            .map(|code| json!({ "code": code, "effect": null, "names": null }))
            .collect(),
        _ => Vec::new(),
    }
}

/// The `music` field of `POST /api/apply`.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MusicChange {
    /// A `code` of `features.music.effects`.
    pub(crate) effect: i64,
    /// In the bounds of `features.music.sensitivity`.
    pub(crate) sensitivity: Option<i64>,
    /// `None` leaves the colors to the light.
    pub(crate) color: Option<Hex>,
}

impl MusicChange {
    pub(crate) fn verb(&self) -> govee_toolkit::Music {
        govee_toolkit::Music::new(
            self.effect,
            self.sensitivity,
            None,
            self.color.as_ref().map(Hex::rgb),
        )
    }
}
