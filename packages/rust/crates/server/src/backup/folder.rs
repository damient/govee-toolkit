//! The work folder in an import, and its copy for `/api/backup/restore`.
//!
//! An import writes the files of the zip to `<work>/.import.new`, moves the
//! folders that it replaces to `<work>/.import.bak`, and moves the new ones
//! in. `work.import.bak` in the configuration folder holds the path of that
//! work folder. A rename stays in one file system, so it does not copy audio.

use std::path::{Path, PathBuf};
use std::{fs, io};

use super::archive::PARTS;
use crate::storage::{self, Storage};
use crate::work::discard;

const STAGED: &str = ".import.new";
const KEPT: &str = ".import.bak";

fn marker(storage: &Storage) -> PathBuf {
    storage.dir.join("work.import.bak")
}

fn remove_dir(path: &Path) -> io::Result<()> {
    match fs::remove_dir_all(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// An empty `<work>/.import.new`. A folder that an earlier import left goes.
pub(crate) fn stage(work: &Path) -> io::Result<PathBuf> {
    let staged = work.join(STAGED);
    remove_dir(&staged)?;
    fs::create_dir_all(&staged)?;
    Ok(staged)
}

/// Deletes the folder that [`stage`] made, after a failed import.
pub(crate) fn unstage(work: &Path) {
    let _ = remove_dir(&work.join(STAGED));
}

/// Puts the staged folders in place and keeps the replaced ones. The copy of
/// an earlier import goes to the trash.
pub(crate) fn swap(storage: &Storage, work: &Path) -> io::Result<()> {
    forget(storage)?;
    let kept = work.join(KEPT);
    if kept.exists() {
        discard(&storage.trash, &kept)?;
    }
    fs::create_dir_all(&kept)?;
    let staged = work.join(STAGED);
    for part in PARTS {
        move_if_there(&work.join(part), &kept.join(part))?;
        move_if_there(&staged.join(part), &work.join(part))?;
    }
    remove_dir(&staged)?;
    let path = work.to_string_lossy();
    storage::write(&marker(storage), path.as_bytes(), false)
}

fn move_if_there(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// The work folder that the last import replaced, if the server keeps its
/// copy.
pub(crate) fn kept(storage: &Storage) -> io::Result<Option<PathBuf>> {
    Ok(storage::read(&marker(storage))?
        .map(PathBuf::from)
        .filter(|work| work.join(KEPT).is_dir()))
}

/// An import with no work folder: the copy of an earlier import goes to the
/// trash, because a restore must not put it back.
pub(crate) fn forget(storage: &Storage) -> io::Result<()> {
    if let Some(work) = kept(storage)? {
        discard(&storage.trash, &work.join(KEPT))?;
    }
    storage::remove(&marker(storage))
}

/// Puts back the folders from before the import. The imported ones go to
/// the trash.
pub(crate) fn undo(storage: &Storage) -> io::Result<()> {
    if let Some(work) = kept(storage)? {
        let kept = work.join(KEPT);
        for part in PARTS {
            let path = work.join(part);
            if path.exists() {
                discard(&storage.trash, &path)?;
            }
            move_if_there(&kept.join(part), &path)?;
        }
        remove_dir(&kept)?;
    }
    storage::remove(&marker(storage))
}
