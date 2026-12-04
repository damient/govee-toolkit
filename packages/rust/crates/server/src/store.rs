//! A JSON file that the server holds in memory and writes through.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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

pub(crate) trait Checked:
    Sized + Default + Clone + PartialEq + Serialize + DeserializeOwned
{
    fn checked(self) -> Result<Self, String>;

    /// The file holds a secret, so only its owner can read it.
    fn private(&self) -> bool {
        false
    }

    fn parse(text: &str) -> Result<Self, String> {
        let value: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        value.checked()
    }
}

#[derive(Debug, Default)]
pub(crate) struct JsonStore<T> {
    /// `None` keeps the content in memory alone.
    path: Option<PathBuf>,
    data: Mutex<Arc<T>>,
    /// Held across a file write, so that writes stay in order and a reader
    /// never waits on one.
    writer: Mutex<()>,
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
            data: Mutex::new(Arc::new(data)),
            writer: Mutex::new(()),
        })
    }

    pub(crate) fn get(&self) -> Arc<T> {
        Arc::clone(&self.data.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn writer(&self) -> MutexGuard<'_, ()> {
        self.writer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn swap(&self, value: T) {
        *self.data.lock().unwrap_or_else(PoisonError::into_inner) = Arc::new(value);
    }

    /// `None` deletes the file. `keep` copies it to `.import.bak` first. A
    /// failed write leaves the content as it was.
    pub(crate) fn set(&self, value: Option<T>, keep: bool) -> io::Result<()> {
        let _writer = self.writer();
        self.write(value.as_ref(), keep)?;
        self.swap(value.unwrap_or_default());
        Ok(())
    }

    /// `change` works on a copy: an error leaves the content as it was.
    /// Answers `None`, and writes nothing, when the copy is unchanged.
    pub(crate) fn try_update<E: From<io::Error>>(
        &self,
        change: impl FnOnce(&mut T) -> Result<(), E>,
    ) -> Result<Option<Arc<T>>, E> {
        let _writer = self.writer();
        let current = self.get();
        let mut next = T::clone(&current);
        change(&mut next)?;
        if next == *current {
            return Ok(None);
        }
        self.write(Some(&next), false)?;
        self.swap(next);
        Ok(Some(self.get()))
    }

    /// [`JsonStore::try_update`] for a change that cannot fail.
    pub(crate) fn update(&self, change: impl FnOnce(&mut T)) -> io::Result<Arc<T>> {
        let changed = self.try_update(|data| {
            change(data);
            Ok::<_, io::Error>(())
        })?;
        Ok(changed.unwrap_or_else(|| self.get()))
    }

    /// The caller holds the writer lock.
    fn write(&self, value: Option<&T>, keep: bool) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let text = value.map(storage::json_text).transpose()?;
        let private = value.is_some_and(Checked::private);
        storage::put(path, text.as_deref(), private, keep)
    }
}

/// `None` where the file does not exist.
pub(crate) fn read<T: Checked>(path: &Path) -> io::Result<Option<T>> {
    let Some(text) = storage::read(path)? else {
        return Ok(None);
    };
    T::parse(&text)
        .map(Some)
        .map_err(|e| storage::invalid(format!("{}: {e}", path.display())))
}
