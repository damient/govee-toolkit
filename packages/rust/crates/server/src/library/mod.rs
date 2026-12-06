//! `/api/library`: the tracks, the scenes and the effect modules of the work
//! folder. A deletion moves the item to the trash.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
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

mod cues;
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
    /// Called after a write of a scene that exists, so that the player
    /// renders the new file when it holds that scene.
    on_save: OnceLock<OnSave>,
    rooms: Arc<crate::rooms::Store>,
}

/// Takes the track (`None` for a scene with no track), the scene id and the
/// scene.
pub(crate) type SaveHook = Box<dyn Fn(Option<&str>, &str, &Scene) + Send + Sync>;

pub(crate) struct OnSave(SaveHook);

impl std::fmt::Debug for OnSave {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OnSave")
    }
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

/// Where a scene lives: in the folder of a track, or in `scenes/` of the
/// work folder when it has no track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    Track(String),
    Free,
}

impl Place {
    /// A scene with no track gives its duration. A scene of a track gives
    /// none: the track gives it.
    pub(crate) fn fit(&self, scene: &Scene) -> Result<(), Failure> {
        match (self, scene.duration) {
            (Self::Free, None) => Err(Failure::Invalid(
                "duration: a scene with no track must give its duration".to_owned(),
            )),
            (Self::Track(_), Some(_)) => Err(Failure::Invalid(
                "duration: a scene of a track takes the duration of the track".to_owned(),
            )),
            _ => Ok(()),
        }
    }
}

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
    pub(crate) fn new(folder: Arc<Folder>, rooms: Arc<crate::rooms::Store>) -> Self {
        Self {
            folder,
            rooms,
            writer: Mutex::new(()),
            host: EffectHost::default(),
            loaded: Mutex::new(BTreeMap::new()),
            on_save: OnceLock::new(),
        }
    }

    /// Sets the hook that a write of a scene calls. A second call is ignored.
    pub(crate) fn on_save(&self, hook: SaveHook) {
        self.on_save.set(OnSave(hook)).ok();
    }

    fn saved(&self, place: &Place, id: &str, scene: &Scene) {
        if let Some(OnSave(hook)) = self.on_save.get() {
            let track = match place {
                Place::Track(track) => Some(track.as_str()),
                Place::Free => None,
            };
            hook(track, id, scene);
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

    /// The folder that holds `scenes/` for `place`.
    pub(crate) fn scene_dir(&self, place: &Place) -> Result<PathBuf, Failure> {
        match place {
            Place::Track(track) => Ok(self.track(track)?.0),
            Place::Free => self.root(),
        }
    }

    pub(crate) fn scene(&self, place: &Place, id: &str) -> Result<Scene, Failure> {
        let dir = self.scene_dir(place)?;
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
        let root = self.root()?;
        let scenes = self.scene_entries(&Place::Free, &root);
        Ok(json!({ "folder": root, "tracks": tracks, "scenes": scenes, "effects": effects }))
    }

    pub(crate) fn track_entry(&self, id: &str) -> Value {
        let (dir, track) = match self.track(id) {
            Ok(found) => found,
            Err(error) => {
                return json!({ "id": id, "title": null, "audio": null, "duration": null,
                    "scenes": [], "error": error.message() });
            }
        };
        let scenes = self.scene_entries(&Place::Track(id.to_owned()), &dir);
        json!({ "id": id, "title": track.title, "audio": track.audio,
            "duration": track.duration, "scenes": scenes, "error": null })
    }

    /// The scenes of `dir/scenes`. A scene with no track gives its duration.
    fn scene_entries(&self, place: &Place, dir: &Path) -> Vec<Value> {
        ids(&dir.join("scenes"), Some("json"))
            .unwrap_or_default()
            .into_iter()
            .map(|scene| match self.scene(place, &scene) {
                Ok(s) if *place == Place::Free => json!({ "id": scene, "name": s.name,
                    "room": s.room, "mode": s.mode, "favorite": s.favorite,
                    "duration": s.duration, "error": null }),
                Ok(s) => json!({ "id": scene, "name": s.name, "room": s.room, "mode": s.mode,
                    "favorite": s.favorite, "error": null }),
                Err(error) => json!({ "id": scene, "name": null, "room": null,
                    "error": error.message() }),
            })
            .collect()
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
            "/library/scenes",
            post(scenes::create_free).layer(DefaultBodyLimit::max(SCENE_MAX)),
        )
        .route(
            "/library/scenes/{scene}",
            get(scenes::get_free)
                .put(scenes::put_free)
                .delete(scenes::remove_free)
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
