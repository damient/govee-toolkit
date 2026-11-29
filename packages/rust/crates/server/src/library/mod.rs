//! `/api/library`: the tracks, the scenes and the effect modules of the work
//! folder. A deletion moves the item to the trash.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;
use std::{fs, io};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use crate::refuse;
use crate::stage::{EffectHost, EffectModule, Modules, Scene, Track};
use crate::work::{Folder, discard, is_id};

pub(crate) mod effects;
pub(crate) mod scenes;
pub(crate) mod tracks;

/// The largest track import: the audio, the music data and the scenes.
pub(crate) const TRACK_MAX: usize = 1 << 30;
/// The largest effect module.
pub(crate) const MODULE_MAX: usize = 64 << 20;
/// The largest scene.
pub(crate) const SCENE_MAX: usize = 16 << 20;

#[derive(Debug)]
pub(crate) struct Library {
    folder: Arc<Folder>,
    /// Held while a write picks an id and creates the item.
    writer: Mutex<()>,
    /// One per server: it compiles every module.
    host: EffectHost,
    /// The modules that loaded, by path, with the time and the size of
    /// their file. A load compiles the module, so a listing reuses it.
    loaded: Mutex<BTreeMap<PathBuf, (SystemTime, u64, EffectModule)>>,
}

/// A refusal of a route of the work folder.
#[derive(Debug)]
pub(crate) enum Failure {
    NotFound(&'static str),
    Invalid(String),
    Conflict(String),
    Io(io::Error),
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl Failure {
    pub(crate) fn message(&self) -> String {
        match self {
            Self::NotFound(what) => (*what).to_owned(),
            Self::Invalid(error) | Self::Conflict(error) => error.clone(),
            Self::Io(error) => error.to_string(),
        }
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        match self {
            Self::NotFound(what) => refuse(StatusCode::NOT_FOUND, what),
            Self::Invalid(error) => refuse(StatusCode::BAD_REQUEST, &error),
            Self::Conflict(error) => refuse(StatusCode::CONFLICT, &error),
            Self::Io(error) => refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
        }
    }
}

pub(crate) type Answer = Result<Response, Failure>;

const NO_FILES: &str = "this server keeps no files";
pub(crate) const NO_TRACK: &str = "there is no track with this id";
pub(crate) const NO_SCENE: &str = "there is no scene with this id";

/// The disk waits outside the async workers, which the `lan` send path
/// shares.
pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Failure> + Send + 'static,
) -> Result<T, Failure> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| Failure::Io(io::Error::other(e)))?
}

pub(crate) fn json_file(path: &Path, value: &impl serde::Serialize) -> io::Result<()> {
    crate::storage::write(path, crate::storage::json_text(value)?.as_bytes(), false)
}

fn not_found(error: io::Error, what: &'static str) -> Failure {
    if error.kind() == io::ErrorKind::NotFound {
        Failure::NotFound(what)
    } else {
        Failure::Io(error)
    }
}

impl Library {
    pub(crate) fn new(folder: Arc<Folder>) -> Self {
        Self {
            folder,
            writer: Mutex::new(()),
            host: EffectHost::default(),
            loaded: Mutex::new(BTreeMap::new()),
        }
    }

    /// Compiles a module and checks its manifest.
    pub(crate) fn load(&self, script: &[u8]) -> Result<EffectModule, String> {
        if std::str::from_utf8(script).is_err() {
            return Err("the script must be UTF-8 text".to_owned());
        }
        self.host.load(script).map_err(|e| e.to_string())
    }

    /// The module of a file, compiled again when the file changed.
    fn module(&self, path: &Path) -> Result<EffectModule, String> {
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        let stamp = (meta.modified().map_err(|e| e.to_string())?, meta.len());
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((time, len, module)) = loaded.get(path)
            && (*time, *len) == stamp
        {
            return Ok(module.clone());
        }
        let module = self.load(&fs::read(path).map_err(|e| e.to_string())?)?;
        loaded.insert(path.to_owned(), (stamp.0, stamp.1, module.clone()));
        Ok(module)
    }

    /// Every module of the work folder that loads.
    pub(crate) fn modules(&self) -> Result<Modules, Failure> {
        let dir = self.effects()?;
        let mut modules = Modules::new();
        for id in ids(&dir, Some(EFFECT))? {
            if let Ok(module) = self.module(&dir.join(format!("{id}.{EFFECT}"))) {
                modules.insert(module);
            }
        }
        Ok(modules)
    }

    pub(crate) fn folder(&self) -> &Folder {
        &self.folder
    }

    pub(crate) fn writer(&self) -> MutexGuard<'_, ()> {
        self.writer.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn root(&self) -> Result<PathBuf, Failure> {
        self.folder.path().ok_or(Failure::NotFound(NO_FILES))
    }

    pub(crate) fn tracks(&self) -> Result<PathBuf, Failure> {
        Ok(self.root()?.join("tracks"))
    }

    pub(crate) fn effects(&self) -> Result<PathBuf, Failure> {
        Ok(self.root()?.join("effects"))
    }

    /// The folder and the `track.json` of a track.
    pub(crate) fn track(&self, id: &str) -> Result<(PathBuf, Track), Failure> {
        if !is_id(id) {
            return Err(Failure::NotFound(NO_TRACK));
        }
        let dir = self.tracks()?.join(id);
        let text = fs::read(dir.join("track.json")).map_err(|e| not_found(e, NO_TRACK))?;
        let track = serde_json::from_slice(&text)
            .map_err(|e| Failure::Io(crate::storage::invalid(format!("track.json: {e}"))))?;
        Ok((dir, track))
    }

    pub(crate) fn scene_path(dir: &Path, id: &str) -> Result<PathBuf, Failure> {
        if !is_id(id) {
            return Err(Failure::NotFound(NO_SCENE));
        }
        Ok(dir.join("scenes").join(format!("{id}.json")))
    }

    pub(crate) fn scene(&self, track: &str, id: &str) -> Result<Scene, Failure> {
        let (dir, _) = self.track(track)?;
        let text = fs::read(Self::scene_path(&dir, id)?).map_err(|e| not_found(e, NO_SCENE))?;
        serde_json::from_slice(&text).map_err(|e| Failure::Invalid(format!("the scene: {e}")))
    }

    pub(crate) fn discard(&self, path: &Path) -> Result<(), Failure> {
        let trash = self.folder.trash().ok_or(Failure::NotFound(NO_FILES))?;
        discard(trash, path).map_err(Failure::Io)
    }

    fn list(&self) -> Result<Value, Failure> {
        let tracks = ids(&self.tracks()?, None)?
            .into_iter()
            .map(|id| self.track_entry(&id))
            .collect::<Vec<_>>();
        let effects = self.effects()?;
        let effects = ids(&effects, Some(EFFECT))?
            .into_iter()
            .map(
                |id| match self.module(&effects.join(format!("{id}.{EFFECT}"))) {
                    Ok(module) => {
                        json!({ "id": id, "manifest": module.manifest(), "error": null })
                    }
                    Err(error) => json!({ "id": id, "manifest": null, "error": error }),
                },
            )
            .collect::<Vec<_>>();
        Ok(json!({ "folder": self.root()?, "tracks": tracks, "effects": effects }))
    }

    pub(crate) fn track_entry(&self, id: &str) -> Value {
        let (dir, track) = match self.track(id) {
            Ok(found) => found,
            Err(error) => {
                return json!({ "id": id, "title": null, "audio": null, "duration": null,
                    "scenes": [], "error": error.message() });
            }
        };
        let scenes = ids(&dir.join("scenes"), Some("json"))
            .unwrap_or_default()
            .into_iter()
            .map(|scene| match self.scene(id, &scene) {
                Ok(s) => json!({ "id": scene, "name": s.name, "room": s.room, "error": null }),
                Err(error) => json!({ "id": scene, "name": null, "room": null,
                    "error": error.message() }),
            })
            .collect::<Vec<_>>();
        json!({ "id": id, "title": track.title, "audio": track.audio,
            "duration": track.duration, "scenes": scenes, "error": null })
    }
}

/// The extension of an effect script in `effects/`.
pub(crate) const EFFECT: &str = "luau";

/// The ids in `dir`, sorted: the folders, or the files with `extension`.
/// A folder that does not exist holds none.
pub(crate) fn ids(dir: &Path, extension: Option<&str>) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut ids = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let id = match extension {
            None if path.is_dir() => path.file_name(),
            Some(ext) if path.extension().is_some_and(|e| e == ext) => path.file_stem(),
            _ => None,
        };
        if let Some(id) = id.and_then(|id| id.to_str()).filter(|id| is_id(id)) {
            ids.push(id.to_owned());
        }
    }
    ids.sort();
    Ok(ids)
}

pub(crate) async fn list(State(library): State<Arc<Library>>) -> Answer {
    let listed = blocking(move || library.list()).await?;
    Ok(Json(listed).into_response())
}

pub(crate) fn routes(library: Arc<Library>) -> axum::Router {
    use axum::extract::DefaultBodyLimit;
    use axum::routing::{get, post};
    axum::Router::new()
        .route("/library", get(list))
        .route(
            "/library/tracks",
            post(tracks::import).layer(DefaultBodyLimit::max(TRACK_MAX)),
        )
        .route(
            "/library/tracks/{track}",
            axum::routing::delete(tracks::remove),
        )
        .route("/library/tracks/{track}/audio", get(tracks::audio))
        .route("/library/tracks/{track}/music", get(tracks::music))
        .route(
            "/library/tracks/{track}/scenes",
            post(scenes::create).layer(DefaultBodyLimit::max(SCENE_MAX)),
        )
        .route(
            "/library/tracks/{track}/scenes/{scene}",
            get(scenes::get)
                .put(scenes::put)
                .delete(scenes::remove)
                .layer(DefaultBodyLimit::max(SCENE_MAX)),
        )
        .route(
            "/library/effects",
            post(effects::import).layer(DefaultBodyLimit::max(MODULE_MAX)),
        )
        .route(
            "/library/effects/{module}",
            get(effects::export).delete(effects::remove),
        )
        .with_state(library)
}
