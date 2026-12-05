//! `features.music` of a light: the effects that its `music` and
//! `music_transfer` entries play, and the controls of each.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use govee_toolkit::codec::music::{Control, Entry, FrameControls, Music, Resolved, Transfer};
use govee_toolkit::{MusicControls, MusicSupport, MusicTransferSupport, Supported};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::studio::Hex;

/// Above this count of identifiers with no table, the light lists no effect.
const MAX_UNNAMED: i64 = 64;

/// The control of `devices/music/controls.yaml` that labels the `soft` field
/// of the single frame.
const STYLE: &str = "style";

fn library() -> &'static Music {
    static LIBRARY: OnceLock<Music> = OnceLock::new();
    // `cargo test` reads the embedded files, so the default is never taken.
    LIBRARY.get_or_init(|| Music::embedded().unwrap_or_default())
}

/// `null` without a `music` entry. Each effect carries its code, the id of
/// the library or `null`, its names by language, and its `controls`. A model
/// that no table names gets one effect per identifier of the range, with no
/// id.
pub(crate) fn features(supported: &Supported, sku: &str) -> Value {
    let Some(music) = supported.music else {
        return Value::Null;
    };
    json!({
        "effects": effects(music, supported.music_transfer, sku),
        "sensitivity": music.sensitivity,
        "color": music.color,
    })
}

fn fits(range: Option<[i64; 2]>, code: i64) -> bool {
    range.is_none_or(|[low, high]| (low..=high).contains(&code))
}

fn effects(music: MusicSupport, transfer: Option<MusicTransferSupport>, sku: &str) -> Vec<Value> {
    let library = library();
    if let Some(table) = library.table(sku) {
        return table
            .effects
            .iter()
            .filter_map(|entry| {
                let controls = controls(music, transfer, entry)?;
                let names = library
                    .effects
                    .get(&entry.effect)
                    .map(|effect| &effect.names);
                Some(json!({
                    "code": entry.code,
                    "effect": entry.effect,
                    "names": names,
                    "controls": controls,
                }))
            })
            .collect();
    }
    let plain = frame(music, None);
    match music.effect {
        Some([low, high]) if high - low < MAX_UNNAMED => (low..=high)
            .map(|code| json!({ "code": code, "effect": null, "names": null, "controls": plain }))
            .collect(),
        _ => Vec::new(),
    }
}

/// `None` for an effect that the light cannot play: a transfer with no
/// `music_transfer` entry, no LED count or a code out of range, or a frame
/// effect out of the range of the `music` entry.
fn controls(
    music: MusicSupport,
    transfer: Option<MusicTransferSupport>,
    entry: &Entry,
) -> Option<Value> {
    match &entry.transfer {
        Some(spec) => {
            let support = transfer.filter(|support| fits(support.effect, entry.code))?;
            let leds = support.leds.and_then(|leds| i64::try_from(leds).ok());
            transferred(&entry.effect, spec, leds)
        }
        None => fits(music.effect, entry.code).then(|| frame(music, entry.frame)),
    }
}

/// What the light takes, where the library does not say what the phone
/// controller offers: the color where the entry takes one, and no `soft`.
fn frame(music: MusicSupport, offered: Option<FrameControls>) -> Value {
    let offered = offered.unwrap_or(FrameControls {
        soft: false,
        color: music.color,
    });
    let soft = (offered.soft && music.soft)
        .then(|| library().controls.get(STYLE))
        .flatten();
    json!({ "kind": "frame", "color": offered.color && music.color, "soft": soft })
}

fn transferred(key: &str, spec: &Transfer, leds: Option<i64>) -> Option<Value> {
    let library = library();
    let params = spec.resolve(key, &library.controls, leds).ok()?;
    let params: Vec<Value> = params
        .iter()
        .filter_map(|param| Some(param_json(param, library.controls.get(&param.control)?)))
        .collect();
    let colors: Vec<Hex> = spec.colors.default.iter().copied().map(Hex::from).collect();
    Some(json!({
        "kind": "transfer",
        "colors": { "range": spec.colors.range, "default": colors },
        "params": params,
    }))
}

fn param_json(param: &Resolved, control: &Control) -> Value {
    json!({
        "control": param.control,
        "kind": param.kind,
        "names": control.names,
        "options": control.options,
        "min": param.min,
        "max": param.max,
        "default": param.default,
    })
}

/// The `music` field of `POST /api/apply`.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MusicChange {
    /// A `code` of `features.music.effects`.
    pub(crate) effect: i64,
    /// In the bounds of `features.music.sensitivity`.
    pub(crate) sensitivity: Option<i64>,
    /// `None` leaves the colors to the light. A frame effect only.
    pub(crate) color: Option<Hex>,
    /// In fades rather than on the beat. A frame effect only.
    #[serde(default)]
    pub(crate) soft: Option<bool>,
    /// The color list of a transfer effect. Missing sends the default list.
    #[serde(default)]
    pub(crate) colors: Option<Vec<Hex>>,
    /// By `control` of the params of a transfer effect. A color is packed as
    /// `0xRRGGBB`.
    #[serde(default)]
    pub(crate) params: Option<BTreeMap<String, i64>>,
}

impl MusicChange {
    pub(crate) fn verb(&self) -> govee_toolkit::Verb {
        let music = govee_toolkit::Music::new(
            self.effect,
            self.sensitivity,
            self.soft,
            self.color.as_ref().map(Hex::rgb),
        );
        let controls = MusicControls {
            colors: self.colors.iter().flatten().map(Hex::rgb).collect(),
            values: self.params.clone().unwrap_or_default(),
        };
        govee_toolkit::Verb::MusicWith(music, controls)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use govee_toolkit::codec::{Catalog, Mode};

    use super::*;

    fn listed(sku: &str, mode: Mode) -> Vec<Value> {
        let catalog = Catalog::embedded().unwrap();
        let device = catalog.devices().find(|d| d.sku == sku).unwrap();
        let features = features(&Supported::of(device, mode), sku);
        features["effects"].as_array().unwrap().clone()
    }

    fn rope(mode: Mode) -> Vec<Value> {
        listed("H61A0", mode)
    }

    fn by_key<'a>(effects: &'a [Value], key: &str) -> &'a Value {
        effects
            .iter()
            .find(|effect| effect["effect"] == key)
            .unwrap()
    }

    #[test]
    fn the_rope_lists_the_transfer_effects_with_their_controls() {
        let effects = rope(Mode::Lan);
        assert_eq!(effects.len(), 11);
        let keys = &by_key(&effects, "piano_keys")["controls"];
        assert_eq!(keys["kind"], "transfer");
        assert_eq!(keys["colors"]["range"], json!([1, 8]));
        assert_eq!(keys["params"][0]["control"], "keys");
        assert_eq!(keys["params"][0]["min"], 9);
        assert_eq!(keys["params"][0]["max"], 26);
        assert_eq!(keys["params"][0]["names"]["fr"], "Nombre de touches");
        let direction = &by_key(&effects, "fountain")["controls"]["params"][0];
        assert_eq!(direction["options"][1]["value"], 1);
    }

    #[test]
    fn a_frame_effect_offers_what_the_phone_controller_and_the_entry_both_take() {
        let effects = rope(Mode::Lan);
        let energetic = &by_key(&effects, "energetic")["controls"];
        assert_eq!(energetic["kind"], "frame");
        assert_eq!(energetic["color"], false);
        assert!(energetic["soft"].is_null());
        let rhythm = &by_key(&effects, "rhythm")["controls"];
        assert_eq!(rhythm["color"], true);
        assert_eq!(rhythm["soft"]["options"][1]["names"]["en"], "Soft");
        assert_eq!(
            by_key(&effects, "spectrum")["controls"]["soft"],
            Value::Null
        );
    }

    #[test]
    fn a_mode_with_no_music_transfer_entry_lists_the_frame_effects_alone() {
        let effects = rope(Mode::Cloud);
        assert!(
            effects
                .iter()
                .all(|effect| effect["controls"]["kind"] == "frame")
        );
    }

    #[test]
    fn one_effect_takes_the_controls_of_its_table() {
        let effects = listed("H6022", Mode::Ble);
        assert_eq!(effects.len(), 8);
        let energetic = &by_key(&effects, "energetic")["controls"];
        assert_eq!(energetic["kind"], "transfer");
        assert_eq!(energetic["params"][0]["default"], 1);
        let waves = &by_key(&effects, "light_waves")["controls"];
        assert_eq!(waves["params"][1]["options"][1]["names"]["en"], "Down");
    }
}
