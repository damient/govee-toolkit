//! `requires:` across an `include:` (`docs/catalog-updates.md`).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use govee_toolkit::codec::Requires;
use serde_norway::Value;

fn devices() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../devices")
}

fn files(dir: &Path) -> BTreeMap<String, Value> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        if path.extension().is_some_and(|e| e == "yaml") && name != "schema.yaml" {
            let text = std::fs::read_to_string(&path).unwrap();
            let value = serde_norway::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"));
            out.insert(name, value);
        }
    }
    out
}

fn requires(file: &Value) -> Option<Requires> {
    file.get("requires")
        .map(|value| serde_norway::from_value(value.clone()).unwrap())
}

/// The families that a device file or a listing names in `include:`, and in
/// the `draw.include` of a model row.
fn includes(file: &Value) -> Vec<String> {
    let include = file
        .get("include")
        .or_else(|| file.get("device").and_then(|device| device.get("include")));
    let rows = file
        .get("models")
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten();
    include
        .and_then(Value::as_sequence)
        .into_iter()
        .flatten()
        .chain(rows.filter_map(|row| row.get("draw")?.get("include")))
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect()
}

/// Each `include:` whose family needs a later build than the file declares.
fn violations(
    families: &BTreeMap<String, Value>,
    includers: &BTreeMap<String, Value>,
) -> Vec<String> {
    let by_name: BTreeMap<&str, Option<Requires>> = families
        .values()
        .filter_map(|family| Some((family.get("family")?.as_str()?, requires(family))))
        .collect();
    let mut out = Vec::new();
    for (name, file) in includers {
        let own = requires(file);
        for family in includes(file) {
            let Some(Some(needed)) = by_name.get(family.as_str()) else {
                continue;
            };
            if own.is_none_or(|own| own < *needed) {
                out.push(format!(
                    "{name}: includes `{family}`, which requires {needed}; \
                     set `requires: \"{needed}\"` or later"
                ));
            }
        }
    }
    out
}

#[test]
fn a_file_requires_at_least_what_its_families_require() {
    let root = devices();
    let families = files(&root.join("families"));
    let mut includers = files(&root);
    includers.extend(files(&root.join("listed")));
    let found = violations(&families, &includers);
    assert!(found.is_empty(), "\n{}", found.join("\n"));
}

#[test]
fn the_check_finds_a_family_that_needs_a_later_build() {
    let yaml = |text: &str| serde_norway::from_str::<Value>(text).unwrap();
    let families = BTreeMap::from([(
        "new.yaml".to_owned(),
        yaml("family: new\nrequires: \"1.30\""),
    )]);
    let includers = BTreeMap::from([
        ("A.yaml".to_owned(), yaml("include: [new]")),
        (
            "B.yaml".to_owned(),
            yaml("requires: \"1.29\"\ninclude: [new]"),
        ),
        (
            "C.yaml".to_owned(),
            yaml("requires: \"1.30\"\ninclude: [new]"),
        ),
        ("L.yaml".to_owned(), yaml("device:\n  include: [new]")),
    ]);
    let found = violations(&families, &includers);
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found.iter().all(|line| !line.starts_with("C.yaml")));
}
