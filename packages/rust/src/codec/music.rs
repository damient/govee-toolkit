//! The music effects of `devices/music/`: a name per effect, and per model
//! the effect each identifier of the `music` entry plays.
//!
//! The tables come from the configuration of the phone controller. They are
//! not verified on a unit: a device file records what somebody watched.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::error::{Error, Result};
use super::{EMBEDDED_MUSIC, SCHEMA_VERSION};

/// One effect of the library: its names, by language code.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// `en` is always present.
    pub names: BTreeMap<String, String>,
}

/// One identifier of a [`Table`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The value of the `effect` argument.
    pub code: i64,
    /// A key of [`Music::effects`].
    pub effect: String,
}

/// The effects that one group of models lists, in the order of the phone
/// controller.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Table {
    /// Unique in the library.
    pub id: String,
    /// The models that list these effects.
    pub skus: Vec<String>,
    /// What the table was read from.
    pub source: String,
    /// The sub-mode byte of the music frame that the phone controller sends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub_mode: Option<u8>,
    /// Each code at most once.
    pub effects: Vec<Entry>,
}

/// Every effect and every table. Several tables can name one model: the
/// phone controller picks among them by firmware version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Music {
    /// By identifier, such as `spectrum`.
    pub effects: BTreeMap<String, Effect>,
    /// In the order of the files.
    pub tables: Vec<Table>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    schema_version: u32,
    #[serde(default)]
    effects: BTreeMap<String, Effect>,
    #[serde(default)]
    tables: Vec<Table>,
}

impl Music {
    /// The files compiled into this build.
    ///
    /// # Errors
    ///
    /// [`Error::DeviceFile`] if a file does not parse, and
    /// [`Error::MusicTable`] if an effect has no `en` name, or a table has the
    /// id of another, names an unknown effect, or lists a code twice.
    pub fn embedded() -> Result<Self> {
        Self::from_sources(EMBEDDED_MUSIC.iter().copied())
    }

    /// Build the library from `(file name, YAML)` pairs.
    ///
    /// # Errors
    ///
    /// See [`Music::embedded`].
    pub fn from_sources<'a>(sources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Self> {
        let mut music = Self::default();
        for (file, yaml) in sources {
            let parsed: File =
                serde_norway::from_str(yaml).map_err(|source| Error::DeviceFile {
                    file: file.to_owned(),
                    source: Box::new(source),
                })?;
            if parsed.schema_version != SCHEMA_VERSION {
                return Err(Error::SchemaVersion {
                    file: file.to_owned(),
                    found: parsed.schema_version,
                    supported: SCHEMA_VERSION,
                });
            }
            music.effects.extend(parsed.effects);
            music.tables.extend(parsed.tables);
        }
        music.check()?;
        Ok(music)
    }

    fn check(&self) -> Result<()> {
        let bad = |table: &str, reason: String| Error::MusicTable {
            table: table.to_owned(),
            reason,
        };
        if let Some((id, _)) = self
            .effects
            .iter()
            .find(|(_, effect)| !effect.names.contains_key("en"))
        {
            return Err(bad(id, "the effect has no `en` name".to_owned()));
        }
        let mut ids = BTreeSet::new();
        for table in &self.tables {
            if !ids.insert(table.id.as_str()) {
                return Err(bad(&table.id, "another table has this id".to_owned()));
            }
            let mut codes = BTreeSet::new();
            for entry in &table.effects {
                if !self.effects.contains_key(&entry.effect) {
                    return Err(bad(&table.id, format!("no effect `{}`", entry.effect)));
                }
                if !codes.insert(entry.code) {
                    return Err(bad(
                        &table.id,
                        format!("code {} is listed twice", entry.code),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The one table that names `sku`, case ignored. `None` when no table or
    /// several tables name it: nothing here chooses by firmware version.
    #[must_use]
    pub fn table(&self, sku: &str) -> Option<&Table> {
        let mut naming = self.tables.iter().filter(|table| {
            table
                .skus
                .iter()
                .any(|named| named.eq_ignore_ascii_case(sku))
        });
        let first = naming.next()?;
        naming.next().is_none().then_some(first)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const EFFECTS: &str = "schema_version: 1\neffects:\n  spectrum: { names: { en: Spectrum } }\n";

    #[test]
    fn the_embedded_library_reads() {
        let music = Music::embedded().unwrap();
        assert!(!music.effects.is_empty());
    }

    #[test]
    fn a_table_finds_its_model_in_any_case() {
        let tables = "schema_version: 1\ntables:\n  - { id: a, skus: [H1234], source: s, effects: [{ code: 3, effect: spectrum }] }\n";
        let music = Music::from_sources([("e.yaml", EFFECTS), ("t.yaml", tables)]).unwrap();
        assert_eq!(music.table("h1234").unwrap().id, "a");
        assert!(music.table("H9999").is_none());
    }

    #[test]
    fn a_model_that_two_tables_name_gets_no_table() {
        let tables = "schema_version: 1\ntables:\n  - { id: a, skus: [H1], source: s, effects: [] }\n  - { id: b, skus: [h1], source: s, effects: [] }\n";
        let music = Music::from_sources([("e.yaml", EFFECTS), ("t.yaml", tables)]).unwrap();
        assert!(music.table("H1").is_none());
    }

    #[test]
    fn an_unknown_effect_a_repeated_code_and_a_repeated_id_are_refused() {
        for tables in [
            "  - { id: a, skus: [H1], source: s, effects: [{ code: 1, effect: nothing }] }\n",
            "  - { id: a, skus: [H1], source: s, effects: [{ code: 1, effect: spectrum }, { code: 1, effect: spectrum }] }\n",
            "  - { id: a, skus: [H1], source: s, effects: [] }\n  - { id: a, skus: [H2], source: s, effects: [] }\n",
        ] {
            let yaml = format!("schema_version: 1\ntables:\n{tables}");
            let refused = Music::from_sources([("e.yaml", EFFECTS), ("t.yaml", yaml.as_str())]);
            assert!(matches!(refused, Err(Error::MusicTable { .. })), "{tables}");
        }
    }
}
