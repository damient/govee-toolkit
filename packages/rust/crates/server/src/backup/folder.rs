//! `work.import.bak` in the configuration folder names the copy to restore.
//! A rename stays in one file system, so it does not copy audio.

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

pub(crate) fn unstage(work: &Path) {
    let _ = remove_dir(&work.join(STAGED));
}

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

pub(crate) fn kept(storage: &Storage) -> io::Result<Option<PathBuf>> {
    Ok(storage::read(&marker(storage))?
        .map(PathBuf::from)
        .filter(|work| work.join(KEPT).is_dir()))
}

/// The copy of an earlier import goes to the trash, out of reach of a restore.
pub(crate) fn forget(storage: &Storage) -> io::Result<()> {
    if let Some(work) = kept(storage)? {
        discard(&storage.trash, &work.join(KEPT))?;
    }
    storage::remove(&marker(storage))
}

/// The imported folders go to the trash.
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
