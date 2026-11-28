//! A JSON file that the server holds in memory and writes through.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::storage;

/// The longest name of a room, a device or a preset, in characters.
pub(crate) const NAME_MAX: usize = 64;

/// The highest `n` of the ids `{prefix}{n}`, or 0.
pub(crate) fn last_id<'a>(ids: impl Iterator<Item = &'a str>, prefix: &str) -> u64 {
    ids.filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
}

pub(crate) trait Checked: Sized + Default + Clone + Serialize + DeserializeOwned {
    fn checked(self) -> Result<Self, String>;
}

#[derive(Debug, Default)]
pub(crate) struct JsonStore<T> {
    /// `None` keeps the content in memory alone.
    path: Option<PathBuf>,
    data: Mutex<T>,
}

impl<T: Checked> JsonStore<T> {
    /// A file that does not exist is the default.
    pub(crate) fn open(path: Option<PathBuf>) -> io::Result<Self> {
        let data = match &path {
            Some(path) => read(path)?.unwrap_or_default(),
            None => T::default(),
        };
        Ok(Self {
            path,
            data: Mutex::new(data),
        })
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, T> {
        self.data.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn get(&self) -> T {
        self.lock().clone()
    }

    /// `None` deletes the file. `keep` copies it to `.import.bak` first. A
    /// failed write leaves the content as it was.
    pub(crate) fn set(&self, value: Option<T>, keep: bool) -> io::Result<()> {
        let mut data = self.lock();
        self.write(value.as_ref(), keep)?;
        *data = value.unwrap_or_default();
        Ok(())
    }

    /// `change` works on a copy: an error from it or from the write leaves
    /// the content as it was. An unchanged copy writes nothing.
    pub(crate) fn update<E: From<io::Error>>(
        &self,
        change: impl FnOnce(&mut T) -> Result<(), E>,
    ) -> Result<T, E>
    where
        T: PartialEq,
    {
        let mut data = self.lock();
        let mut next = data.clone();
        change(&mut next)?;
        if next != *data {
            self.write(Some(&next), false)?;
            *data = next;
        }
        Ok(data.clone())
    }

    /// The caller holds the lock.
    fn write(&self, value: Option<&T>, keep: bool) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let text = value.map(storage::json_text).transpose()?;
        storage::put(path, text.as_deref(), false, keep)
    }
}

/// `None` where the file does not exist.
pub(crate) fn read<T: Checked>(path: &Path) -> io::Result<Option<T>> {
    let Some(text) = storage::read(path)? else {
        return Ok(None);
    };
    let invalid = |e: String| storage::invalid(format!("{}: {e}", path.display()));
    let value: T = serde_json::from_str(&text).map_err(|e| invalid(e.to_string()))?;
    value.checked().map(Some).map_err(invalid)
}
