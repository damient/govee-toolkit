//! The track routes of `/api/library`.

use std::fs;
use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use axum::Json;
use axum::body::Body;
use axum::extract::multipart::Field;
use axum::extract::{Multipart, Path, Request, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use serde_json::json;
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;
use tower_http::services::ServeFile;

use super::{Answer, Failure, Library, blocking, json_file};
use crate::events;
use crate::stage::{AUDIO_EXTENSIONS, Music, MusicData, Scene, Track};
use crate::work::{slug, unique};

/// Checks `music.json` and answers its duration.
pub(crate) fn music_of(bytes: &[u8]) -> Result<Music, String> {
    let data: MusicData =
        serde_json::from_slice(bytes).map_err(|e| format!("`music.json` is not valid: {e}"))?;
    Music::new(data).map_err(|e| format!("`music.json`: {e}"))
}

/// `music.json`, or a conflict when the track has none.
pub(crate) fn read_music(dir: &FsPath) -> Result<Vec<u8>, Failure> {
    fs::read(dir.join("music.json")).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Failure::Conflict(
            "the track has no music data: import it again with its `music.json`".to_owned(),
        ),
        _ => Failure::Io(e),
    })
}

/// What an import read before it writes the track.
#[derive(Debug, Default)]
struct Import {
    audio: Option<String>,
    music: Option<(Vec<u8>, f64)>,
    title: Option<String>,
    scenes: Vec<Scene>,
}

fn invalid(error: impl std::fmt::Display) -> Failure {
    Failure::Invalid(error.to_string())
}

/// A folder of its own under `tracks/`, which the import renames at the end.
fn staging(tracks: &FsPath) -> std::io::Result<PathBuf> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = tracks.join(format!(
        ".import-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("scenes"))?;
    Ok(dir)
}

async fn save_audio(field: &mut Field<'_>, dir: &FsPath) -> Result<(String, String), Failure> {
    let file_name = field.file_name().unwrap_or_default().to_owned();
    let path = FsPath::new(&file_name);
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .filter(|e| AUDIO_EXTENSIONS.contains(&e.as_str()))
        .ok_or_else(|| {
            invalid(format!(
                "the audio must be one of {}",
                AUDIO_EXTENSIONS.join(", ")
            ))
        })?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let name = format!("audio.{extension}");
    let mut file = tokio::fs::File::create(dir.join(&name)).await?;
    while let Some(chunk) = field.chunk().await.map_err(invalid)? {
        file.write_all(&chunk).await?;
    }
    file.sync_all().await?;
    Ok((name, stem.to_owned()))
}

async fn read(mut multipart: Multipart, dir: &FsPath) -> Result<Import, Failure> {
    let mut import = Import::default();
    let mut audio_stem = String::new();
    while let Some(mut field) = multipart.next_field().await.map_err(invalid)? {
        match field.name().unwrap_or_default() {
            "audio" if import.audio.is_none() => {
                let (name, stem) = save_audio(&mut field, dir).await?;
                import.audio = Some(name);
                audio_stem = stem;
            }
            "music" if import.music.is_none() => {
                let bytes = field.bytes().await.map_err(invalid)?;
                let music = music_of(&bytes).map_err(Failure::Invalid)?;
                import.music = Some((bytes.to_vec(), music.duration()));
            }
            "title" => import.title = Some(field.text().await.map_err(invalid)?),
            "scene" => {
                let bytes = field.bytes().await.map_err(invalid)?;
                let scene: Scene = serde_json::from_slice(&bytes)
                    .map_err(|e| invalid(format!("a scene is not valid: {e}")))?;
                scene.check().map_err(invalid)?;
                import.scenes.push(scene);
            }
            other => return Err(invalid(format!("the import does not take `{other}`"))),
        }
    }
    let title = import.title.as_deref().map_or("", str::trim);
    if title.is_empty() {
        import.title = Some(audio_stem);
    }
    Ok(import)
}

fn write(library: &Library, dir: &FsPath, import: Import) -> Result<String, Failure> {
    let audio = import
        .audio
        .ok_or_else(|| invalid("the import needs `audio`"))?;
    let duration = match import.music {
        Some((music, duration)) => {
            crate::storage::write(&dir.join("music.json"), &music, false)?;
            duration
        }
        None => crate::player::audio_duration(&dir.join(&audio)).map_err(Failure::Invalid)?,
    };
    let title = import.title.unwrap_or_default().trim().to_owned();
    let mut taken: Vec<String> = Vec::new();
    for scene in import.scenes {
        let id = unique(&slug(&scene.name, "scene"), |id| {
            taken.iter().any(|t| t == id)
        });
        json_file(&dir.join("scenes").join(format!("{id}.json")), &scene)?;
        taken.push(id);
    }
    let tracks = library.tracks()?;
    let _writer = library.writer();
    let id = unique(&slug(&title, "track"), |id| tracks.join(id).exists());
    let track = Track {
        version: 1,
        title,
        audio,
        duration,
    };
    json_file(&dir.join("track.json"), &track)?;
    fs::rename(dir, tracks.join(&id))?;
    Ok(id)
}

/// Multipart: `audio`, an optional `music`, an optional `title`, and any
/// count of `scene`. A track with no `music` plays alone: a Stage scene
/// needs the music data.
pub(crate) async fn import(State(library): State<Arc<Library>>, multipart: Multipart) -> Answer {
    let tracks = library.tracks()?;
    let dir = blocking(move || staging(&tracks).map_err(Failure::Io)).await?;
    let kept = dir.clone();
    let shared = Arc::clone(&library);
    let result = match read(multipart, &dir).await {
        Ok(import) => blocking(move || write(&shared, &kept, import)).await,
        Err(error) => Err(error),
    };
    if result.is_err() {
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
    let id = result?;
    let entry = blocking(move || Ok(library.track_entry(&id))).await?;
    let answer = (StatusCode::CREATED, Json(json!({ "track": entry })));
    Ok(events::changed(answer.into_response(), vec!["library"]))
}

/// The audio file, with range requests.
pub(crate) async fn audio(
    State(library): State<Arc<Library>>,
    Path(track): Path<String>,
    request: Request,
) -> Answer {
    let (dir, track) = blocking(move || library.track(&track)).await?;
    let name = FsPath::new(&track.audio);
    if name.file_name() != Some(name.as_os_str()) {
        return Err(Failure::NotFound(super::NO_TRACK));
    }
    let Ok(response) = ServeFile::new(dir.join(name)).oneshot(request).await;
    Ok(response.map(Body::new))
}

pub(crate) async fn music(
    State(library): State<Arc<Library>>,
    Path(track): Path<String>,
) -> Answer {
    let bytes = blocking(move || {
        let (dir, _) = library.track(&track)?;
        read_music(&dir)
    })
    .await?;
    Ok(([(header::CONTENT_TYPE, "application/json")], bytes).into_response())
}

pub(crate) async fn remove(
    State(library): State<Arc<Library>>,
    Path(track): Path<String>,
) -> Answer {
    let deleted = track.clone();
    blocking(move || {
        let (dir, _) = library.track(&track)?;
        library.discard(&dir)
    })
    .await?;
    let answer = Json(json!({ "deleted": deleted })).into_response();
    Ok(events::changed(answer, vec!["library"]))
}
