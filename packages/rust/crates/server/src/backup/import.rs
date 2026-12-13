//! `POST /api/backup`: a zip from `GET /api/backup`, or the JSON document
//! that an older server exported.

use std::fs::File;
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::Json;
use axum::body::Body;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use serde_json::json;
use tokio::io::AsyncWriteExt;

use super::archive::{self, Archive, BACKUP_MAX, MAGIC};
use super::{Backup, NOT_A_BACKUP, Plan, folder, settle, validate, write};
use crate::storage::{self, Storage};
use crate::{events, refuse};

/// In bytes: the JSON document holds no audio.
const DOCUMENT_MAX: u64 = 64 << 20;
/// In bytes: the work folder, `backup.json` and the headers of the zip.
const UPLOAD_MAX: u64 = BACKUP_MAX + (1 << 30);

enum Failure {
    Bad(String),
    TooLarge,
    Io(io::Error),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        match self {
            Self::Bad(error) => refuse(StatusCode::BAD_REQUEST, &error),
            Self::TooLarge => refuse(
                StatusCode::PAYLOAD_TOO_LARGE,
                "the backup file is too large",
            ),
            Self::Io(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
        }
    }
}

/// The body goes to a file: a zip can hold gigabytes of audio.
async fn receive(body: Body, path: &Path) -> Result<(), Failure> {
    let mut file = tokio::fs::File::create(path).await?;
    let mut stream = body.into_data_stream();
    let mut total = 0_u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(io::Error::other)?;
        total += chunk.len() as u64;
        if total > UPLOAD_MAX {
            return Err(Failure::TooLarge);
        }
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    Ok(())
}

fn read_plan(path: &Path, storage: &Storage) -> Result<(Plan, Option<Archive>), Failure> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut head = [0_u8; 4];
    let zip = size >= 4 && {
        file.read_exact(&mut head)?;
        file.rewind()?;
        &head == MAGIC
    };
    let credentials = storage.credentials();
    if zip {
        let archive = archive::open(file, NOT_A_BACKUP).map_err(Failure::Bad)?;
        let plan = validate(&archive.document, &credentials).map_err(Failure::Bad)?;
        return Ok((plan, Some(archive)));
    }
    if size > DOCUMENT_MAX {
        return Err(Failure::Bad(NOT_A_BACKUP.to_owned()));
    }
    let mut body = Vec::new();
    file.read_to_end(&mut body)?;
    let plan = validate(&body, &credentials).map_err(Failure::Bad)?;
    Ok((plan, None))
}

fn damaged(error: io::Error) -> Failure {
    if error.kind() == io::ErrorKind::InvalidData {
        Failure::Bad("the backup file is damaged".to_owned())
    } else {
        Failure::Io(error)
    }
}

/// Nothing is written unless the whole file is valid and the work folder of
/// the zip is on the disk. The setting `work_folder` of this server stays.
fn apply(backup: &Backup, storage: &Storage, upload: &Path) -> Result<bool, Failure> {
    let (mut plan, archive) = read_plan(upload, storage)?;
    // A path of another machine: the import keeps the folder of this one.
    let local = backup.server.get().settings.work_folder.clone();
    plan.server.settings.work_folder = local;
    let share = plan.server.settings.share;
    let Some(mut archive) = archive else {
        write(backup, storage, plan, true)?;
        folder::forget(storage)?;
        return Ok(share);
    };
    let work = plan
        .server
        .settings
        .work_folder
        .clone()
        .unwrap_or_else(|| storage.work.clone());
    let staged = folder::stage(&work)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", work.display())))?;
    let written = archive
        .extract(&staged)
        .map_err(damaged)
        .and_then(|()| write(backup, storage, plan, true).map_err(Failure::Io));
    if let Err(failure) = written {
        folder::unstage(&work);
        return Err(failure);
    }
    folder::swap(storage, &work)?;
    Ok(share)
}

pub(crate) async fn import(State(backup): State<Arc<Backup>>, body: Body) -> Response {
    let storage = match backup.admit() {
        Ok(storage) => storage.clone(),
        Err(answer) => return answer,
    };
    let upload: PathBuf = storage
        .dir
        .join(format!(".backup-{}.tmp", uuid::Uuid::new_v4()));
    if let Err(error) = std::fs::create_dir_all(&storage.dir) {
        return Failure::Io(error).into_response();
    }
    let received = receive(body, &upload).await;
    let shared = Arc::clone(&backup);
    let path = upload.clone();
    let applied = match received {
        Ok(()) => storage::blocking(move || Ok::<_, io::Error>(apply(&shared, &storage, &path)))
            .await
            .unwrap_or_else(|error| Err(Failure::Io(error))),
        Err(failure) => Err(failure),
    };
    let _ = storage::remove(&upload);
    match applied {
        Ok(share) => {
            settle(&backup, share).await;
            events::changed(
                Json(json!({ "imported": true })).into_response(),
                vec!["all"],
            )
        }
        Err(failure) => failure.into_response(),
    }
}
