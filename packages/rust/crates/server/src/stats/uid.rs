//! The visitor ID of the statistics (`uid`): one per settings folder, kept in
//! `stats-id`. The switch off deletes it, so the next send makes a new one.

use std::path::PathBuf;
use std::sync::Mutex;

use crate::storage;
use crate::sync::lock;

const MAX: usize = 64;

#[derive(Debug)]
pub(crate) struct Uid {
    path: Option<PathBuf>,
    value: Mutex<Option<String>>,
}

impl Uid {
    /// With no `path`, the ID lives for the run.
    pub(crate) fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            value: Mutex::new(None),
        }
    }

    /// Reads `stats-id`, or makes a new ID and writes it. It blocks on the
    /// disk. A failed write keeps the ID for the run.
    pub(crate) fn get(&self) -> String {
        let mut value = lock(&self.value);
        if let Some(uid) = value.as_ref() {
            return uid.clone();
        }
        let path = self.path.as_deref();
        let read = path
            .and_then(|path| storage::read(path).ok().flatten())
            .map(|text| text.trim().to_owned())
            .filter(|text| valid(text));
        let uid = read.unwrap_or_else(|| {
            let uid = uuid::Uuid::new_v4().to_string();
            if let Some(path) = path
                && let Err(error) = storage::write(path, uid.as_bytes(), true)
            {
                tracing::debug!("stats: uid write failed: {error}");
            }
            uid
        });
        *value = Some(uid.clone());
        uid
    }

    pub(crate) fn forget(&self) {
        *lock(&self.value) = None;
        if let Some(path) = &self.path
            && let Err(error) = storage::remove(path)
        {
            tracing::debug!("stats: uid remove failed: {error}");
        }
    }
}

fn valid(text: &str) -> bool {
    !text.is_empty() && text.len() <= MAX && text.bytes().all(|b| b.is_ascii_graphic())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn the_id_survives_a_restart_and_goes_with_the_switch() {
        let dir = std::env::temp_dir().join(format!("govee-stats-id-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("stats-id");
        let first = Uid::new(Some(file.clone())).get();
        assert_eq!(first.len(), 36);
        let again = Uid::new(Some(file.clone()));
        assert_eq!(again.get(), first);
        again.forget();
        assert!(!file.exists());
        assert_ne!(again.get(), first);
        std::fs::write(&file, "x".repeat(65)).unwrap();
        assert_eq!(Uid::new(Some(file)).get().len(), 36);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
