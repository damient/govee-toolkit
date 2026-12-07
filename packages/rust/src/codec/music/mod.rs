//! The music effects of `devices/music/`: a name per effect, how the phone
//! controller drives it, and per model the effect each identifier of the
//! `music` entry plays.
//!
//! The tables and the controls come from the phone controller. They are not
//! verified on a unit: a device file records what somebody watched.

mod effect;
mod formula;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

pub use effect::{
    Choice, ColorList, Control, ControlKind, FrameControls, LEDS, Param, Resolved, Transfer,
};
pub use formula::Formula;
use serde::{Deserialize, Serialize};

use super::EMBEDDED_MUSIC;
use super::error::{Error, Result};
use super::load::{check_version, device_file};

/// One effect of the library.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// By language code. `en` is always present.
    pub names: BTreeMap<String, String>,
}

/// One identifier of a [`Table`]. One effect can take other controls and
/// other bytes in another table.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// The value of the `effect` argument.
    pub code: i64,
    /// A key of [`Music::effects`].
    pub effect: String,
    /// The effect plays from the single music frame. `None` where nobody
    /// read which fields the phone controller offers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<FrameControls>,
    /// The effect needs the chunked transfer before the frame that plays it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transfer: Option<Transfer>,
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

/// Every effect, every control and every table. Several tables can name one
/// model: the phone controller picks among them by firmware version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Music {
    /// By identifier, such as `spectrum`.
    pub effects: BTreeMap<String, Effect>,
    /// By key, such as `gradient`.
    pub controls: BTreeMap<String, Control>,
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
    controls: BTreeMap<String, Control>,
    #[serde(default)]
    tables: Vec<Table>,
}

impl Music {
    /// The files compiled into this build.
    ///
    /// # Errors
    ///
    /// [`Error::DeviceFile`] if a file does not parse, and
    /// [`Error::MusicTable`] if an effect, a control or an option has no `en`
    /// name, a choice has no option, or a table has the id of another, names
    /// an unknown effect, lists a code twice, or carries a transfer that does
    /// not hold together.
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
            let parsed: File = serde_norway::from_str(yaml).map_err(|e| device_file(file, e))?;
            check_version(file, parsed.schema_version)?;
            music.effects.extend(parsed.effects);
            music.controls.extend(parsed.controls);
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
        for (id, control) in &self.controls {
            let named = control.names.contains_key("en")
                && control
                    .options
                    .iter()
                    .all(|option| option.names.contains_key("en"));
            if !named {
                return Err(bad(
                    id,
                    "the control or an option has no `en` name".to_owned(),
                ));
            }
            if control.options.is_empty() == (control.kind == ControlKind::Choice) {
                return Err(bad(id, "only a `choice` control has options".to_owned()));
            }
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
                let problems = entry
                    .transfer
                    .as_ref()
                    .map(|transfer| transfer.problems(&self.controls))
                    .unwrap_or_default();
                if let Some(problem) = problems.into_iter().next() {
                    return Err(bad(&table.id, format!("`{}`: {problem}", entry.effect)));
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

    /// The transfer of effect `code` on `sku`, with the key of its effect.
    /// `None` for an effect that plays from the music frame alone.
    ///
    /// # Errors
    ///
    /// [`Error::MusicParam`] if `controlled` is `true` and the effect has no
    /// transfer: the music frame takes no controls.
    pub fn transfer(
        &self,
        sku: &str,
        code: i64,
        controlled: bool,
    ) -> Result<Option<(&str, &Transfer)>> {
        let found = self.entry(sku, code);
        if let Some(entry) = found
            && let Some(transfer) = &entry.transfer
        {
            return Ok(Some((entry.effect.as_str(), transfer)));
        }
        if !controlled {
            return Ok(None);
        }
        Err(Error::MusicParam {
            effect: found.map_or_else(|| code.to_string(), |entry| entry.effect.clone()),
            reason: "the effect takes no controls".to_owned(),
        })
    }

    /// The entry of `code` in the table of `sku`. `None` where
    /// [`Music::table`] gives no table or the table lists no such code.
    #[must_use]
    pub fn entry(&self, sku: &str, code: i64) -> Option<&Entry> {
        self.table(sku)?
            .effects
            .iter()
            .find(|entry| entry.code == code)
    }
}
