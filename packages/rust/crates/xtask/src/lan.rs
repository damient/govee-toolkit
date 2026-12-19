//! `docs/lan-supported-devices.md` and `devices/listed/govee-lan.yaml`.

use std::collections::BTreeSet;
use std::path::Path;

use govee_toolkit::codec::{Catalog, Geometry};
use serde_json::Value;

/// Everything after this line of `govee-lan.yaml` is generated.
const MODELS: &str = "\nmodels:\n";

pub(crate) fn source_block(list: &Value) -> String {
    format!(
        "**Source:** <{}>\n**Retrieved:** {}\n**Entries:** {}\n",
        text(list, "source"),
        text(list, "retrieved"),
        models(list).len(),
    )
}

pub(crate) fn model_table(list: &Value, catalog: &Catalog) -> String {
    let mut out = String::from(
        "| SKU | Model | Category | Definition |\n| --- | ----- | -------- | ---------- |\n",
    );
    for model in sorted(list) {
        let sku = text(model, "sku");
        let definition = match catalog.device(sku) {
            Ok(device) if device.listing.is_some() => "listed, not verified".to_owned(),
            Ok(device) => format!("[`{0}`](../devices/{0}.yaml)", device.sku),
            Err(_) => "none".to_owned(),
        };
        out.push_str(&format!(
            "| `{sku}` | {} | {} | {definition} |\n",
            text(model, "name"),
            text(model, "category"),
        ));
    }
    out
}

pub(crate) fn listing(
    path: &Path,
    file: &str,
    list: &Value,
    elsewhere: &BTreeSet<String>,
) -> String {
    let start = file
        .find(MODELS)
        .unwrap_or_else(|| panic!("{} has no `models:` line", path.display()))
        + MODELS.len();
    let mut updated = file[..start].to_owned();
    for model in sorted(list)
        .into_iter()
        .filter(|model| !elsewhere.contains(&text(model, "sku").to_uppercase()))
    {
        let length = length_m(model).map_or_else(String::new, |m| format!(", length_m: {m}"));
        updated.push_str(&format!(
            "  - {{ sku: {}, name: {}, category: {}{length} }}\n",
            quoted(text(model, "sku")),
            quoted(&model_name(text(model, "name"))),
            quoted(text(model, "category")),
        ));
    }
    updated
}

/// The categories of the source whose models are one strip or one rope.
const LINES: [&str; 4] = [
    "RGBIC Strip Lights",
    "RGB Strip Lights",
    "Strip Lights",
    "Neon Rope Light",
];

/// The lit length that the model name gives, as `(5m)` or `(2*10m)`, in
/// metres. A kit of two strips gives the sum: Studio draws it as one chain.
pub(crate) fn length_m(model: &Value) -> Option<f64> {
    if !LINES.contains(&text(model, "category")) {
        return None;
    }
    let name = text(model, "name");
    let inside = &name[name.rfind('(')? + 1..];
    let inside = inside.strip_suffix(')')?.strip_suffix('m')?;
    let (count, each) = inside.split_once('*').unwrap_or(("1", inside));
    let length = count.parse::<f64>().ok()? * each.parse::<f64>().ok()?;
    (length.is_finite() && length > 0.0).then_some(length)
}

/// Panics when a listed model has no `length_m` that its name gives, or one
/// that its name does not give. The hand-written listings carry it too.
pub(crate) fn check_lengths(list: &Value, catalog: &Catalog) {
    let wrong: Vec<String> = models(list)
        .iter()
        .filter_map(|model| {
            let device = catalog.device(text(model, "sku")).ok()?;
            device.listing.as_ref()?;
            let found = match device.geometry {
                Some(Geometry::Line { length_m }) => Some(length_m),
                _ => None,
            };
            let expected = length_m(model);
            (found != expected).then(|| {
                format!(
                    "{}: length_m {found:?}, the name gives {expected:?}",
                    device.sku
                )
            })
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "devices/listed/:\n  {}",
        wrong.join("\n  ")
    );
}

fn model_name(name: &str) -> String {
    name.replace("Govee ", "")
}

fn sorted(list: &Value) -> Vec<&Value> {
    let mut rows: Vec<&Value> = models(list).iter().collect();
    rows.sort_by_key(|model| text(model, "sku"));
    rows
}

/// A JSON string is a valid YAML double-quoted scalar.
fn quoted(value: &str) -> String {
    Value::from(value).to_string()
}

fn models(list: &Value) -> &[Value] {
    list.get("models")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("docs/lan-supported-devices.json: an entry has no `{key}`"))
}
