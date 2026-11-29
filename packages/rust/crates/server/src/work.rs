//! The work folder: the tracks, the scenes and the effects of the user.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use crate::storage::{Storage, Trash};
use crate::studio;

/// The longest id, in characters.
pub(crate) const ID_MAX: usize = 64;

#[derive(Debug)]
pub(crate) struct Folder {
    /// `None` keeps no files: every route of the work folder answers 404.
    storage: Option<Storage>,
    store: Arc<studio::Store>,
}

impl Folder {
    pub(crate) fn new(storage: Option<Storage>, store: Arc<studio::Store>) -> Self {
        Self { storage, store }
    }

    /// The setting `work_folder`, or the default of the storage.
    pub(crate) fn path(&self) -> Option<PathBuf> {
        let storage = self.storage.as_ref()?;
        let set = self.store.get().server.settings.work_folder.clone();
        Some(set.unwrap_or_else(|| storage.work.clone()))
    }

    pub(crate) fn storage(&self) -> Option<&Storage> {
        self.storage.as_ref()
    }

    pub(crate) fn trash(&self) -> Option<&Trash> {
        self.storage.as_ref().map(|storage| &storage.trash)
    }
}

/// Lowercase ASCII letters, digits and `-`, 1 to [`ID_MAX`] characters.
pub(crate) fn is_id(text: &str) -> bool {
    (1..=ID_MAX).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// An id made from `name`: `fallback` when nothing of the name is left.
pub(crate) fn slug(name: &str, fallback: &str) -> String {
    let mut id = String::with_capacity(name.len());
    for c in name.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            id.push(c);
        } else if !id.is_empty() && !id.ends_with('-') {
            id.push('-');
        }
    }
    let id = id.trim_end_matches('-');
    if id.is_empty() {
        fallback.to_owned()
    } else {
        id.to_owned()
    }
}

/// `base`, or `base-2`, `base-3`, ... for the first that `taken` refuses.
pub(crate) fn unique(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let fit = |suffix: &str| {
        let mut id: String = base.chars().take(ID_MAX - suffix.len()).collect();
        while id.ends_with('-') {
            id.pop();
        }
        id + suffix
    };
    let first = fit("");
    if !taken(&first) {
        return first;
    }
    (2_u32..=u32::MAX)
        .map(|n| fit(&format!("-{n}")))
        .find(|id| !taken(id))
        .unwrap_or(first)
}

/// Moves a file or a folder to the trash.
pub(crate) fn discard(trash: &Trash, path: &Path) -> io::Result<()> {
    match trash {
        Trash::System => trash::delete(path).map_err(io::Error::other),
        Trash::Dir(dir) => {
            fs::create_dir_all(dir)?;
            let name = path
                .file_name()
                .map_or_else(|| "item".into(), |name| name.to_string_lossy());
            let target = unique(&name, |id| dir.join(id).exists());
            fs::rename(path, dir.join(target))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slug_keeps_letters_and_digits() {
        assert_eq!(slug("Caliente (Remix) 2", "track"), "caliente-remix-2");
        assert_eq!(slug("  --Été--  ", "track"), "t");
        assert_eq!(slug("日本", "track"), "track");
        assert!(is_id(&slug("A b", "x")));
    }

    #[test]
    fn a_clash_adds_a_number_and_the_id_stays_short() {
        assert_eq!(unique("a", |id| id == "a" || id == "a-2"), "a-3");
        let long = "x".repeat(70);
        let id = unique(&long, |id| id.len() == ID_MAX && !id.contains('-'));
        assert_eq!(id.len(), ID_MAX);
        assert!(id.ends_with("-2"));
    }

    #[test]
    fn an_id_is_lowercase_and_plain() {
        assert!(is_id("living-room-2"));
        assert!(!is_id(""));
        assert!(!is_id("A"));
        assert!(!is_id("../x"));
        assert!(!is_id(&"a".repeat(65)));
    }
}
