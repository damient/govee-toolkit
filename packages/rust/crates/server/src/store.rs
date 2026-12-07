//! A JSON file that the server holds in memory and writes through.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Json;
use axum::extract::{Path as AxumPath, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::{events, refuse, storage};

/// The longest name of a room, a device or a preset, in characters.
pub(crate) const NAME_MAX: usize = 64;

/// The highest `n` of the ids `{prefix}{n}`, or 0.
pub(crate) fn last_id<'a>(ids: impl Iterator<Item = &'a str>, prefix: &str) -> u64 {
    ids.filter_map(|id| id.strip_prefix(prefix)?.parse::<u64>().ok())
        .max()
        .unwrap_or(0)
}

/// The refusal of a file that `found` names a version other than `expected`.
pub(crate) fn version(found: &str, expected: &str, what: &str) -> Result<(), String> {
    if found == expected {
        return Ok(());
    }
    Err(format!(
        "the {what} have the version {found}, which this server does not read: update govee-server"
    ))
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
    pub(crate) fn changed(&self, change: impl FnOnce(&mut T)) -> io::Result<Option<Arc<T>>> {
        self.try_update(|data| {
            change(data);
            Ok::<_, io::Error>(())
        })
    }

    /// [`JsonStore::changed`] that answers the content, changed or not.
    pub(crate) fn update(&self, change: impl FnOnce(&mut T)) -> io::Result<Arc<T>> {
        Ok(self.changed(change)?.unwrap_or_else(|| self.get()))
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

/// An entry of a [`Listed`] file: an object with an `id` and a `name`.
pub(crate) trait Entry: Clone + Send + DeserializeOwned + 'static {
    /// A new entry takes the id `{PREFIX}{n}`.
    const PREFIX: &'static str;
    /// The most entries of the file.
    const MAX: usize;
    /// The noun of the errors of a name and of an id: "a scene name".
    const NOUN: &'static str;
    /// The noun of a 404: "there is no basic scene".
    const ONE: &'static str;
    /// The plural of the errors of the list: "two basic scenes".
    const PLURAL: &'static str;

    fn id(&self) -> &str;
    fn id_mut(&mut self) -> &mut String;
    fn name_mut(&mut self) -> &mut String;
    /// The checks of one entry, after the name. `name` is trimmed.
    fn check(&mut self, name: &str) -> Result<(), String>;
}

/// A file that holds a list of [`Entry`] and that `/api` edits one entry at
/// a time, so that a client with an old list loses no entry.
pub(crate) trait Listed: Checked + Send + Sync + 'static {
    type Entry: Entry;
    /// The area of the event that a change sends.
    const AREA: &'static str;

    fn entries(&mut self) -> &mut Vec<Self::Entry>;
    fn answer(&self) -> Response;
    /// Runs after each edit, on the valid list.
    fn tidy(&mut self) {}
}

/// Trims each name and gives each entry with no id the next free id.
pub(crate) fn valid<E: Entry>(list: Vec<E>) -> Result<Vec<E>, String> {
    if list.len() > E::MAX {
        return Err(format!("there are more than {} {}", E::MAX, E::PLURAL));
    }
    let mut next = last_id(list.iter().map(Entry::id), E::PREFIX);
    let mut out: Vec<E> = Vec::with_capacity(list.len());
    for mut entry in list {
        let name = entry.name_mut().trim().to_owned();
        if name.is_empty() || name.chars().count() > NAME_MAX || name.chars().any(char::is_control)
        {
            return Err(format!("a {} name has 1 to {NAME_MAX} characters", E::NOUN));
        }
        entry.check(&name)?;
        let mut id = entry.id().trim().to_owned();
        if id.is_empty() {
            next += 1;
            id = format!("{}{next}", E::PREFIX);
        }
        if out.iter().any(|kept| kept.id() == id) {
            return Err(format!("two {} have the id `{id}`", E::PLURAL));
        }
        *entry.id_mut() = id;
        *entry.name_mut() = name;
        out.push(entry);
    }
    Ok(out)
}

/// [`valid`] for a list read from the file, where each entry has an id.
pub(crate) fn read_list<E: Entry>(list: Vec<E>) -> Result<Vec<E>, String> {
    if list.iter().any(|entry| entry.id().is_empty()) {
        return Err(format!(
            "the {} are not valid: a {} has no id",
            E::PLURAL,
            E::NOUN
        ));
    }
    valid(list)
}

#[derive(Debug)]
pub(crate) struct Refusal(pub(crate) StatusCode, pub(crate) String);

impl From<io::Error> for Refusal {
    fn from(error: io::Error) -> Self {
        Self(StatusCode::INTERNAL_SERVER_ERROR, error.to_string())
    }
}

/// 404 for an id that names no entry.
pub(crate) fn slot<'a, E: Entry>(list: &'a mut [E], id: &str) -> Result<&'a mut E, Refusal> {
    list.iter_mut()
        .find(|entry| entry.id() == id)
        .ok_or_else(|| {
            Refusal(
                StatusCode::NOT_FOUND,
                format!("there is no {} `{id}`", E::ONE),
            )
        })
}

impl<T: Listed> JsonStore<T> {
    /// 400 for a list that [`valid`] refuses.
    pub(crate) fn edit(
        &self,
        edit: impl FnOnce(&mut Vec<T::Entry>) -> Result<(), Refusal>,
    ) -> Result<Option<Arc<T>>, Refusal> {
        self.try_update(|data| {
            edit(data.entries())?;
            let list = std::mem::take(data.entries());
            *data.entries() = valid(list).map_err(|e| Refusal(StatusCode::BAD_REQUEST, e))?;
            data.tidy();
            Ok(())
        })
    }
}

/// Runs `write` off the async workers and answers the content. A change
/// sends the event of [`Listed::AREA`].
pub(crate) async fn written<T: Listed>(
    store: Arc<JsonStore<T>>,
    write: impl FnOnce() -> Result<Option<Arc<T>>, Refusal> + Send + 'static,
) -> Response {
    match storage::blocking(write).await {
        Ok(Some(data)) => events::changed(data.answer(), vec![T::AREA]),
        Ok(None) => store.get().answer(),
        Err(Refusal(status, error)) => refuse(status, &error),
    }
}

async fn change<T: Listed>(
    store: Arc<JsonStore<T>>,
    edit: impl FnOnce(&mut Vec<T::Entry>) -> Result<(), Refusal> + Send + 'static,
) -> Response {
    let shared = Arc::clone(&store);
    written(store, move || shared.edit(edit)).await
}

pub(crate) async fn get<T: Listed>(State(store): State<Arc<JsonStore<T>>>) -> Response {
    store.get().answer()
}

/// The entry takes a new id.
pub(crate) async fn add<T: Listed>(
    State(store): State<Arc<JsonStore<T>>>,
    Json(mut entry): Json<T::Entry>,
) -> Response {
    entry.id_mut().clear();
    change(store, move |list| {
        list.push(entry);
        Ok(())
    })
    .await
}

pub(crate) async fn replace<T: Listed>(
    State(store): State<Arc<JsonStore<T>>>,
    AxumPath(id): AxumPath<String>,
    Json(mut entry): Json<T::Entry>,
) -> Response {
    change(store, move |list| {
        let kept = slot(list, &id)?;
        *entry.id_mut() = id;
        *kept = entry;
        Ok(())
    })
    .await
}

pub(crate) async fn remove<T: Listed>(
    State(store): State<Arc<JsonStore<T>>>,
    AxumPath(id): AxumPath<String>,
) -> Response {
    change(store, move |list| {
        slot(list, &id)?;
        list.retain(|entry| entry.id() != id);
        Ok(())
    })
    .await
}
