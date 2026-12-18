//! An installed catalog release can carry a descriptive field that a later
//! build added. A tolerant load drops that field and keeps the file, so the
//! build keeps the rest of the release. Only the blocks below are tolerant: an
//! unknown field anywhere else can change the bytes sent, and the file stays
//! refused until its `requires:` holds it back. `docs/catalog-updates.md`.

use std::borrow::Cow;

use serde_norway::{Mapping, Value};

use super::error::Result;
use super::load::device_file;
use super::{Catalog, Inner};

impl Catalog {
    /// [`Catalog::from_parts`] for an installed release: an unknown key in
    /// `geometry:` or in a row of `models:` goes, and the file loads.
    #[cfg(any(feature = "transport", test))]
    pub(crate) fn from_bundle_parts<'a, 'b, 'c>(
        sources: impl IntoIterator<Item = (&'a str, &'a str)>,
        families: impl IntoIterator<Item = (&'b str, &'b str)>,
        listings: impl IntoIterator<Item = (&'c str, &'c str)>,
    ) -> Result<Self> {
        let inner = Inner {
            tolerant: true,
            ..Inner::default()
        };
        Self::build(inner, sources, families, listings)
    }
}

impl Inner {
    /// The text to parse: `yaml`, trimmed for an installed release.
    pub(super) fn source<'a>(&self, file: &str, yaml: &'a str) -> Result<Cow<'a, str>> {
        if self.tolerant {
            trim(file, yaml)
        } else {
            Ok(Cow::Borrowed(yaml))
        }
    }
}

/// Every key of `geometry:`. A key that `Geometry` reads goes here too.
pub(super) const GEOMETRY: &[&str] = &["length_m", "width_m", "height_m", "units", "spacing_m"];

/// Every key of a row of `models:` in a listing. A key that the row reads goes
/// here too.
pub(super) const MODEL_ROW: &[&str] = &["sku", "name", "category", "length_m"];

/// `yaml` without the keys that this build does not know in `geometry:` and
/// in each row of `models:`. A `geometry:` left empty goes too.
///
/// # Errors
///
/// [`super::Error::DeviceFile`] if `yaml` does not parse.
pub(super) fn trim<'a>(file: &str, yaml: &'a str) -> Result<Cow<'a, str>> {
    let mut value: Value = serde_norway::from_str(yaml).map_err(|e| device_file(file, e))?;
    let Some(root) = value.as_mapping_mut() else {
        return Ok(Cow::Borrowed(yaml));
    };
    let mut changed = false;
    if let Some(geometry) = root.get_mut("geometry").and_then(Value::as_mapping_mut) {
        changed |= keep(geometry, GEOMETRY);
        if geometry.is_empty() {
            root.remove("geometry");
        }
    }
    if let Some(rows) = root.get_mut("models").and_then(Value::as_sequence_mut) {
        for row in rows.iter_mut().filter_map(Value::as_mapping_mut) {
            changed |= keep(row, MODEL_ROW);
        }
    }
    if !changed {
        return Ok(Cow::Borrowed(yaml));
    }
    serde_norway::to_string(&value)
        .map(Cow::Owned)
        .map_err(|e| device_file(file, e))
}

/// Whether a key went.
fn keep(map: &mut Mapping, known: &[&str]) -> bool {
    let before = map.len();
    map.retain(|key, _| key.as_str().is_some_and(|key| known.contains(&key)));
    map.len() != before
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::trim;
    use crate::codec::Catalog;

    const DEVICE: &str = "schema_version: 1\nsku: \"X1\"\nfamily: \"f\"\nname: \"n\"\n\
                          capabilities: { power: }\n";

    #[test]
    fn a_file_with_known_keys_stays_as_written() {
        let yaml = format!("{DEVICE}geometry: {{ length_m: 3 }}\n");
        assert!(matches!(
            trim("x.yaml", &yaml).unwrap(),
            std::borrow::Cow::Borrowed(_)
        ));
    }

    #[test]
    fn an_unknown_geometry_key_goes_and_the_block_stays() {
        let yaml = format!("{DEVICE}geometry: {{ length_m: 3, curve_m: 1 }}\n");
        let trimmed = trim("x.yaml", &yaml).unwrap();
        assert!(trimmed.contains("length_m"), "{trimmed}");
        assert!(!trimmed.contains("curve_m"), "{trimmed}");
    }

    #[test]
    fn a_geometry_of_unknown_keys_alone_goes() {
        let yaml = format!("{DEVICE}geometry: {{ curve_m: 1 }}\n");
        assert!(!trim("x.yaml", &yaml).unwrap().contains("geometry"));
    }

    #[test]
    fn an_unknown_key_elsewhere_stays_and_is_refused() {
        let yaml = format!("{DEVICE}lumens: 800\n");
        let trimmed = trim("x.yaml", &yaml).unwrap();
        assert!(trimmed.contains("lumens"));
        assert!(Catalog::from_bundle_parts([("x.yaml", trimmed.as_ref())], [], []).is_err());
    }

    #[test]
    fn the_strict_load_refuses_what_the_tolerant_one_drops() {
        let yaml = format!("{DEVICE}geometry: {{ length_m: 3, curve_m: 1 }}\n");
        assert!(Catalog::from_parts([("x.yaml", yaml.as_str())], [], []).is_err());
        let catalog = Catalog::from_bundle_parts([("x.yaml", yaml.as_str())], [], []).unwrap();
        assert!(catalog.device("X1").unwrap().geometry.is_some());
    }

    #[test]
    fn every_known_key_parses_in_the_strict_load() {
        let geometry = format!("{DEVICE}geometry: {{ units: 4, spacing_m: 3 }}\n");
        let line = format!("{DEVICE}geometry: {{ length_m: 3 }}\n");
        let surface = format!("{DEVICE}geometry: {{ width_m: 1, height_m: 2 }}\n");
        for yaml in [geometry, line, surface] {
            assert!(
                Catalog::from_parts([("x.yaml", yaml.as_str())], [], []).is_ok(),
                "{yaml}"
            );
        }
        let listing = "schema_version: 1\nlisting: \"l\"\nsource: \"s\"\n\
                       device: { family: \"f\", capabilities: { power: } }\n\
                       models:\n  - { sku: \"Y1\", name: \"n\", category: \"c\", length_m: 5 }\n";
        assert!(Catalog::from_parts([], [], [("l.yaml", listing)]).is_ok());
    }
}
