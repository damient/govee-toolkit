//! The stores that `backup.json` carries whole, each under one key. The
//! export, the import and the restore read this list alone.

use std::io;
use std::path::Path;

use serde_json::Value;

use super::Backup;
use crate::storage;
use crate::store::{self, Checked, JsonStore};

pub(crate) trait Part: Sync {
    fn key(&self) -> &'static str;
    /// `Err(None)` when the value does not parse. `Err(Some)` names what the
    /// user can read.
    fn checked(&self, value: Value) -> Result<Value, Option<String>>;
    fn export(&self, backup: &Backup) -> io::Result<Value>;
    /// `None` gives the store its default.
    fn set(&self, backup: &Backup, value: Option<Value>, keep: bool) -> io::Result<()>;
    /// `None` when the store keeps no file.
    fn path<'a>(&self, backup: &'a Backup) -> Option<&'a Path>;
    /// The `.import.bak` copy of the file.
    fn kept(&self, backup: &Backup) -> io::Result<Option<Value>>;
}

struct Slot<T: 'static> {
    key: &'static str,
    store: fn(&Backup) -> &JsonStore<T>,
}

impl<T: Checked + Send + Sync> Part for Slot<T> {
    fn key(&self) -> &'static str {
        self.key
    }

    fn checked(&self, value: Value) -> Result<Value, Option<String>> {
        let content: T = serde_json::from_value(value).map_err(|_| None)?;
        let content = content.backed_up().checked().map_err(Some)?;
        serde_json::to_value(content).map_err(|e| Some(e.to_string()))
    }

    fn export(&self, backup: &Backup) -> io::Result<Value> {
        serde_json::to_value((self.store)(backup).get().backed_up()).map_err(storage::invalid)
    }

    fn set(&self, backup: &Backup, value: Option<Value>, keep: bool) -> io::Result<()> {
        let content = value
            .map(serde_json::from_value::<T>)
            .transpose()
            .map_err(storage::invalid)?;
        (self.store)(backup).set(content, keep)
    }

    fn path<'a>(&self, backup: &'a Backup) -> Option<&'a Path> {
        (self.store)(backup).path()
    }

    fn kept(&self, backup: &Backup) -> io::Result<Option<Value>> {
        let Some(path) = self.path(backup) else {
            return Ok(None);
        };
        let content: Option<T> = store::read(&storage::bak(path))?;
        content
            .map(serde_json::to_value)
            .transpose()
            .map_err(storage::invalid)
    }
}

/// A new store that a backup carries takes one line here.
pub(crate) static PARTS: [&dyn Part; 7] = [
    &Slot {
        key: "rooms",
        store: |b| &b.rooms,
    },
    &Slot {
        key: "presets",
        store: |b| &b.presets,
    },
    &Slot {
        key: "stages",
        store: |b| &b.stages,
    },
    &Slot {
        key: "autopilot",
        store: |b| &b.autopilot,
    },
    &Slot {
        key: "dreamview",
        store: |b| &b.dreamview,
    },
    &Slot {
        key: "basic_scenes",
        store: |b| &b.basic,
    },
    &Slot {
        key: "pads",
        store: |b| &b.pads,
    },
];
