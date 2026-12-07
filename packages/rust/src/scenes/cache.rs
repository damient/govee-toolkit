use std::path::PathBuf;
use std::time::SystemTime;

use super::{Error, Scene, parse};

pub(super) fn file(sku: &str) -> Result<PathBuf, Error> {
    let fits = !sku.is_empty() && sku.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !fits {
        return Err(Error::BadSku {
            sku: sku.to_owned(),
        });
    }
    Ok(crate::paths::cache_dir()
        .join("scenes")
        .join(format!("{sku}.json")))
}

/// Read the cached library of `sku`.
///
/// # Errors
///
/// [`Error::NotFetched`] if the cache holds none, [`Error::Unreadable`] if the
/// file does not read as a library, and [`Error::BadSku`].
pub fn load(sku: &str) -> Result<Vec<Scene>, Error> {
    let (text, path) = text(sku)?;
    parse(sku, &text, &path)
}

/// The text of the cached library of `sku`, and its file. Errors as for
/// [`load`].
pub(super) fn text(sku: &str) -> Result<(String, PathBuf), Error> {
    let path = file(sku)?;
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok((text, path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Error::NotFetched {
            sku: sku.to_owned(),
        }),
        Err(e) => Err(Error::Unreadable {
            path,
            reason: e.to_string(),
        }),
    }
}

/// When the cached library of `sku` was last written, or `None` if the cache
/// holds none.
///
/// # Errors
///
/// [`Error::Unreadable`] if the file system gives no time, and
/// [`Error::BadSku`].
pub fn fetched_at(sku: &str) -> Result<Option<SystemTime>, Error> {
    let path = file(sku)?;
    let unreadable = |e: std::io::Error| Error::Unreadable {
        path: path.clone(),
        reason: e.to_string(),
    };
    match std::fs::metadata(&path) {
        Ok(meta) => meta.modified().map(Some).map_err(unreadable),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(unreadable(e)),
    }
}

/// Check that `text` reads as a library of `sku`, then write it to the cache.
///
/// # Errors
///
/// As for [`parse`], and [`Error::Unreadable`] if the write fails.
pub fn store(sku: &str, text: &str) -> Result<Vec<Scene>, Error> {
    let path = file(sku)?;
    let scenes = parse(sku, text, &path)?;
    write(&path, text)?;
    Ok(scenes)
}

pub(super) fn write(path: &std::path::Path, text: impl AsRef<[u8]>) -> Result<(), Error> {
    let put = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, text)
    };
    put().map_err(|e| Error::Unreadable {
        reason: e.to_string(),
        path: path.to_path_buf(),
    })
}
