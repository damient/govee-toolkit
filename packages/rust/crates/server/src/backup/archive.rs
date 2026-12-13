//! The zip of a backup: `backup.json` and the work folder under `work/`.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use axum::body::{Body, Bytes};
use tokio::sync::mpsc;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::storage;

pub(crate) const DOCUMENT: &str = "backup.json";
const WORK: &str = "work/";
/// The folders of the work folder that the server reads.
pub(crate) const PARTS: [&str; 3] = ["tracks", "scenes", "effects"];
/// In bytes. `backup.json` holds no audio.
pub(crate) const DOCUMENT_MAX: u64 = 64 << 20;
/// In bytes, for the whole work folder of one import.
pub(crate) const BACKUP_MAX: u64 = 32 << 30;
const CHUNK: usize = 64 << 10;
/// The first bytes of a zip file.
pub(crate) const MAGIC: &[u8; 4] = b"PK\x03\x04";

/// A name of the work folder that a backup carries: no hidden file, no
/// parent, no separator of the system.
fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains('\\') && !name.contains(':')
}

/// The files of the work folder, as `(name in the zip, path)`. A hidden file,
/// a link and a temporary file of a write stay out.
pub(crate) fn files(work: &Path) -> io::Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    for part in PARTS {
        walk(&work.join(part), part, &mut found)?;
    }
    Ok(found)
}

fn walk(dir: &Path, name: &str, found: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut entries = entries.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let Some(child) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if !plain(&child) {
            continue;
        }
        let kind = entry.file_type()?;
        let child_name = format!("{name}/{child}");
        if kind.is_dir() {
            walk(&entry.path(), &child_name, found)?;
        } else if kind.is_file() {
            found.push((child_name, entry.path()));
        }
    }
    Ok(())
}

fn options(name: &str, size: u64) -> SimpleFileOptions {
    // Audio is compressed already.
    let text = [".json", ".luau"].iter().any(|ext| name.ends_with(ext));
    let method = if text {
        CompressionMethod::Deflated
    } else {
        CompressionMethod::Stored
    };
    SimpleFileOptions::default()
        .compression_method(method)
        .large_file(size >= u64::from(u32::MAX))
}

fn write_zip(out: impl Write, document: &str, files: &[(String, PathBuf)]) -> io::Result<()> {
    let mut zip = ZipWriter::new_stream(out);
    zip.start_file(DOCUMENT, options(DOCUMENT, document.len() as u64))?;
    zip.write_all(document.as_bytes())?;
    for (name, path) in files {
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        zip.start_file(format!("{WORK}{name}"), options(name, size))?;
        io::copy(&mut file, &mut zip)?;
    }
    zip.finish()?.flush()
}

/// Sends what the zip writer writes to the body of the answer.
struct Pipe {
    tx: mpsc::Sender<io::Result<Bytes>>,
    buffer: Vec<u8>,
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.buffer.extend_from_slice(bytes);
        if self.buffer.len() >= CHUNK {
            self.flush()?;
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let chunk = Bytes::from(std::mem::take(&mut self.buffer));
        self.tx
            .blocking_send(Ok(chunk))
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "the client left"))
    }
}

/// The zip, written on a blocking thread while the client reads it. An error
/// in the middle ends the body with an error, so the download fails.
pub(crate) fn stream(document: String, files: Vec<(String, PathBuf)>) -> Body {
    let (tx, rx) = mpsc::channel::<io::Result<Bytes>>(8);
    let errors = tx.clone();
    tokio::task::spawn_blocking(move || {
        let pipe = Pipe {
            tx,
            buffer: Vec::with_capacity(CHUNK),
        };
        if let Err(error) = write_zip(pipe, &document, &files) {
            let _ = errors.blocking_send(Err(error));
        }
    });
    Body::from_stream(futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    }))
}

/// A backup zip whose names are checked.
pub(crate) struct Archive {
    zip: ZipArchive<File>,
    pub(crate) document: Vec<u8>,
}

pub(crate) const DAMAGED: &str = "the backup file is damaged";

fn damaged(_: impl std::fmt::Display) -> String {
    DAMAGED.to_owned()
}

/// `Err` names what the user can read. Every name is checked before a write.
pub(crate) fn open(file: File, not_a_backup: &str) -> Result<Archive, String> {
    let mut zip = ZipArchive::new(file).map_err(damaged)?;
    let mut total = 0_u64;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(damaged)?;
        let name = entry.name().map_err(damaged)?;
        if name == DOCUMENT || name == WORK || (entry.is_dir() && work_name(&name).is_some()) {
            continue;
        }
        if work_name(&name).is_none() {
            return Err(not_a_backup.to_owned());
        }
        total = total.saturating_add(entry.size());
    }
    if total > BACKUP_MAX {
        return Err("the work folder of this backup is too large".to_owned());
    }
    let mut document = Vec::new();
    zip.by_name(DOCUMENT)
        .map_err(|_| not_a_backup.to_owned())?
        .take(DOCUMENT_MAX + 1)
        .read_to_end(&mut document)
        .map_err(damaged)?;
    if document.len() as u64 > DOCUMENT_MAX {
        return Err(not_a_backup.to_owned());
    }
    Ok(Archive { zip, document })
}

/// The path under the work folder, or `None` for a name outside it.
fn work_name(name: &str) -> Option<Vec<&str>> {
    let rest = name.strip_prefix(WORK)?;
    let parts: Vec<&str> = rest.trim_end_matches('/').split('/').collect();
    let first = parts.first()?;
    (PARTS.contains(first) && parts.iter().all(|part| plain(part))).then_some(parts)
}

impl Archive {
    /// Writes the files of `work/` into `into`. A file larger than its
    /// header says is an error.
    pub(crate) fn extract(&mut self, into: &Path) -> io::Result<()> {
        for index in 0..self.zip.len() {
            let mut entry = self.zip.by_index(index)?;
            let name = entry.name()?.into_owned();
            let Some(parts) = work_name(&name) else {
                continue;
            };
            let path = parts
                .iter()
                .fold(into.to_path_buf(), |path, part| path.join(part));
            if entry.is_dir() {
                fs::create_dir_all(&path)?;
                continue;
            }
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            let size = entry.size();
            let mut out = File::create(&path)?;
            let copied = io::copy(&mut (&mut entry).take(size + 1), &mut out)?;
            if copied != size {
                return Err(storage::invalid(damaged(name)));
            }
            out.sync_all()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_name_of_the_work_folder_stays_inside_it() {
        assert!(work_name("work/tracks/a/audio.mp3").is_some());
        assert!(work_name("work/effects/").is_some());
        assert!(work_name("work/tracks/../../x").is_none());
        assert!(work_name("work/other/x").is_none());
        assert!(work_name("work/tracks/.hidden").is_none());
        assert!(work_name("work/tracks//x").is_none());
        assert!(work_name("work/tracks/a\\..\\x").is_none());
        assert!(work_name("tracks/a").is_none());
    }
}
