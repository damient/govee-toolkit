//! `/api/library`. A deletion moves the item to the trash.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::SystemTime;
use std::{fs, io};

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use crate::devices::Sdk;
use crate::stage::{EffectHost, EffectModule, Modules, Scene, Track};
pub(crate) use crate::storage::blocking;
use crate::work::{Folder, discard, is_id};
use crate::{events, refuse};

mod cues;
pub(crate) mod effects;
pub(crate) mod played;
pub(crate) mod scenes;
pub(crate) mod tracks;

/// In bytes, for the audio, the music data and the scenes of one import.
pub(crate) const TRACK_MAX: usize = 1 << 30;
pub(crate) const MODULE_MAX: usize = 64 << 20;
pub(crate) const SCENE_MAX: usize = 16 << 20;

#[derive(Debug)]
pub(crate) struct Library {
    folder: Arc<Folder>,
    /// Held while a write picks an id and creates the item.
    writer: Mutex<()>,
    host: EffectHost,
    loaded: Mutex<BTreeMap<PathBuf, Compiled>>,
    holder: OnceLock<Weak<dyn Holder>>,
    rooms: Arc<crate::rooms::Store>,
    sdk: Arc<Sdk>,
}

/// The time and the size of the file. An unchanged file keeps its `Arc`, so a
/// layer keeps its effect instance.
type Compiled = (SystemTime, u64, Arc<EffectModule>);

/// Lets the player render the new files of the scene that it holds.
pub(crate) trait Holder: Send + Sync {
    /// `track` is `None` for [`Place::Free`].
    fn saved(&self, track: Option<&str>, id: &str, scene: &Scene);
    /// Every module, after an import or a deletion.
    fn modules(&self, modules: &Modules);
}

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

/// The folder of a track, or `scenes/` of the work folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    Track(String),
    Free,
}

impl Place {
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
    pub(crate) fn new(folder: Arc<Folder>, rooms: Arc<crate::rooms::Store>, sdk: Arc<Sdk>) -> Self {
        Self {
            folder,
            rooms,
            sdk,
            writer: Mutex::new(()),
            host: EffectHost::default(),
            loaded: Mutex::new(BTreeMap::new()),
            holder: OnceLock::new(),
        }
    }

    /// A second call does nothing.
    pub(crate) fn hold(&self, holder: Weak<dyn Holder>) {
        self.holder.set(holder).ok();
    }

    fn holder(&self) -> Option<Arc<dyn Holder>> {
        self.holder.get().and_then(Weak::upgrade)
    }

    fn saved(&self, place: &Place, id: &str, scene: &Scene) {
        if let Some(holder) = self.holder() {
            let track = match place {
                Place::Track(track) => Some(track.as_str()),
                Place::Free => None,
            };
            holder.saved(track, id, scene);
        }
    }

    fn modules_changed(&self) {
        if let (Some(holder), Ok(modules)) = (self.holder(), self.modules()) {
            holder.modules(&modules);
        }
    }

    /// Compiles a module and checks its manifest.
    pub(crate) fn load(&self, script: &[u8]) -> Result<EffectModule, String> {
        if std::str::from_utf8(script).is_err() {
            return Err("the script must be UTF-8 text".to_owned());
        }
        self.host.load(script).map_err(|e| e.to_string())
    }

    /// Compiles the file again only when its time or its size changed.
    fn module(&self, path: &Path) -> Result<Arc<EffectModule>, String> {
        let meta = fs::metadata(path).map_err(|e| e.to_string())?;
        let stamp = (meta.modified().map_err(|e| e.to_string())?, meta.len());
        let mut loaded = self.loaded.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((time, len, module)) = loaded.get(path)
            && (*time, *len) == stamp
        {
            return Ok(Arc::clone(module));
        }
        let module = Arc::new(self.load(&fs::read(path).map_err(|e| e.to_string())?)?);
        loaded.insert(path.to_owned(), (stamp.0, stamp.1, module.clone()));
        Ok(module)
    }

    /// Skips a module that does not load.
    pub(crate) fn modules(&self) -> Result<Modules, Failure> {
        let dir = self.effects()?;
        let mut modules = Modules::new();
        for id in ids(&dir, Some(EFFECT))? {
            if let Ok(module) = self.module(&Self::module_file(&dir, &id)) {
                modules.insert_shared(module);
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

    pub(crate) fn module_file(effects: &Path, id: &str) -> PathBuf {
        effects.join(format!("{id}.{EFFECT}"))
    }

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

    pub(crate) fn scene_dir(&self, place: &Place) -> Result<PathBuf, Failure> {
        Ok(self.home(place)?.0)
    }

    fn home(&self, place: &Place) -> Result<(PathBuf, Option<f64>), Failure> {
        match place {
            Place::Track(track) => {
                let (dir, track) = self.track(track)?;
                Ok((dir, Some(track.duration)))
            }
            Place::Free => Ok((self.root()?, None)),
        }
    }

    pub(crate) fn scene(&self, place: &Place, id: &str) -> Result<Scene, Failure> {
        scenes::read(&Self::scene_path(&self.scene_dir(place)?, id)?)
    }

    pub(crate) fn discard(&self, path: &Path) -> Result<(), Failure> {
        let trash = self.folder.trash().ok_or(Failure::NotFound(NO_FILES))?;
        discard(trash, path).map_err(Failure::Io)
    }

    fn list(&self) -> Result<Value, Failure> {
        let played = self.played();
        let tracks = ids(&self.tracks()?, None)?
            .into_iter()
            .map(|id| self.track_entry(&id, &played))
            .collect::<Vec<_>>();
        let effects = self.effects()?;
        let effects = ids(&effects, Some(EFFECT))?
            .into_iter()
            .map(|id| match self.module(&Self::module_file(&effects, &id)) {
                Ok(module) => json!({ "id": id, "manifest": module.manifest(), "error": null }),
                Err(error) => json!({ "id": id, "manifest": null, "error": error }),
            })
            .collect::<Vec<_>>();
        let root = self.root()?;
        let scenes = scenes::entries(&Place::Free, &root, &played);
        Ok(json!({ "folder": root, "tracks": tracks, "scenes": scenes, "effects": effects }))
    }

    pub(crate) fn track_entry(&self, id: &str, played: &played::Played) -> Value {
        let (dir, track) = match self.track(id) {
            Ok(found) => found,
            Err(error) => {
                return json!({ "id": id, "title": null, "audio": null, "duration": null,
                    "scenes": [], "error": error.message() });
            }
        };
        let scenes = scenes::entries(&Place::Track(id.to_owned()), &dir, played);
        json!({ "id": id, "title": track.title, "audio": track.audio,
            "duration": track.duration, "scenes": scenes, "error": null })
    }
}

pub(crate) fn deleted(id: &str) -> Response {
    events::changed(
        Json(json!({ "deleted": id })).into_response(),
        vec!["library"],
    )
}

pub(crate) const EFFECT: &str = "luau";

/// Sorted. A folder that does not exist gives none.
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
    let create = post(scenes::create).layer(DefaultBodyLimit::max(SCENE_MAX));
    let one = get(scenes::get)
        .put(scenes::put)
        .delete(scenes::remove)
        .layer(DefaultBodyLimit::max(SCENE_MAX));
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
        .route("/library/tracks/{track}/scenes", create.clone())
        .route("/library/tracks/{track}/scenes/{scene}", one.clone())
        .route("/library/scenes", create)
        .route("/library/scenes/{scene}", one)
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
