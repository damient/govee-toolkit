//! The stores of `backup.json`: export, import and restore read this list.

use std::io;
use std::path::Path;

use serde_json::Value;

use super::Backup;
use super::content::Content;
use crate::storage;
use crate::store::{self, Checked, JsonStore};

pub(crate) trait Part: Sync {
    fn key(&self) -> &'static str;
    fn content(&self) -> Content;
    /// `Err(None)`: no parse. `Err(Some)`: a message that the user can read.
    fn checked(&self, value: Value) -> Result<Value, Option<String>>;
    fn export(&self, backup: &Backup) -> io::Result<Value>;
    /// `None` gives the store its default.
    fn set(&self, backup: &Backup, value: Option<Value>) -> io::Result<()>;
    /// `None` when the store keeps no file.
    fn path<'a>(&self, backup: &'a Backup) -> Option<&'a Path>;
    fn kept(&self, backup: &Backup) -> io::Result<Option<Value>>;
}

struct Slot<T: 'static> {
    key: &'static str,
    content: Content,
    store: fn(&Backup) -> &JsonStore<T>,
}

impl<T: Checked + Send + Sync> Part for Slot<T> {
    fn key(&self) -> &'static str {
        self.key
    }

    fn content(&self) -> Content {
        self.content
    }

    fn checked(&self, value: Value) -> Result<Value, Option<String>> {
        let content: T = serde_json::from_value(value).map_err(|_| None)?;
        let content = content.backed_up().checked().map_err(Some)?;
        serde_json::to_value(content).map_err(|e| Some(e.to_string()))
    }

    fn export(&self, backup: &Backup) -> io::Result<Value> {
        serde_json::to_value((self.store)(backup).get().backed_up()).map_err(storage::invalid)
    }

    fn set(&self, backup: &Backup, value: Option<Value>) -> io::Result<()> {
        let content = value
            .map(serde_json::from_value::<T>)
            .transpose()
            .map_err(storage::invalid)?;
        (self.store)(backup).set(content, false)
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
        content: Content::Devices,
        store: |b| &b.rooms,
    },
    &Slot {
        key: "presets",
        content: Content::Library,
        store: |b| &b.presets,
    },
    &Slot {
        key: "stages",
        content: Content::Stage,
        store: |b| &b.stages,
    },
    &Slot {
        key: "autopilot",
        content: Content::Autopilot,
        store: |b| &b.autopilot,
    },
    &Slot {
        key: "dreamview",
        content: Content::Live,
        store: |b| &b.dreamview,
    },
    &Slot {
        key: "basic_scenes",
        content: Content::Library,
        store: |b| &b.basic,
    },
    &Slot {
        key: "pads",
        content: Content::Stage,
        store: |b| &b.pads,
    },
];
