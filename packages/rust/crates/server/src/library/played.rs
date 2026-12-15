//! `played.json` of the work folder: when the player last loaded each scene of
//! Stage. The scene file stays as the user wrote it.

use std::collections::BTreeMap;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use super::{Library, Place, json_file};

/// Milliseconds since the Unix epoch, by [`key`].
pub(crate) type Played = BTreeMap<String, u64>;

const FILE: &str = "played.json";

/// `<track>/<scene>`, or `<scene>` for a scene with no track. An id holds no
/// `/`.
pub(crate) fn key(place: &Place, id: &str) -> String {
    match place {
        Place::Track(track) => format!("{track}/{id}"),
        Place::Free => id.to_owned(),
    }
}

impl Library {
    /// A file that does not read gives none.
    pub(crate) fn played(&self) -> Played {
        let Ok(root) = self.root() else {
            return Played::new();
        };
        fs::read(root.join(FILE))
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    pub(crate) fn mark_played(&self, place: &Place, id: &str) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX));
        self.edit_played(|played| {
            played.insert(key(place, id), now);
            true
        });
    }

    pub(crate) fn forget_played(&self, place: &Place, id: &str) {
        self.edit_played(|played| played.remove(&key(place, id)).is_some());
    }

    pub(crate) fn forget_track_played(&self, track: &str) {
        let prefix = format!("{track}/");
        self.edit_played(|played| {
            let before = played.len();
            played.retain(|k, _| !k.starts_with(&prefix));
            played.len() != before
        });
    }

    /// `edit` returns `false` when it changed nothing: the file stays as it is.
    /// A failed write loses the order of the list, not the scene: it logs.
    fn edit_played(&self, edit: impl FnOnce(&mut Played) -> bool) {
        let _writer = self.writer();
        let mut played = self.played();
        if !edit(&mut played) {
            return;
        }
        let written = self
            .root()
            .and_then(|root| Ok(json_file(&root.join(FILE), &played)?));
        if let Err(failure) = written {
            tracing::warn!(error = failure.message(), "cannot write played.json");
        }
    }
}
