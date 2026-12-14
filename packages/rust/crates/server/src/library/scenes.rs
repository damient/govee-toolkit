//! The scene routes of `/api/library`, under a track or under `scenes`.

use std::fs;
use std::path::Path as FsPath;
use std::sync::Arc;

use axum::Json;
use axum::extract::rejection::RawPathParamsRejection;
use axum::extract::{FromRequestParts, Path, RawPathParams, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::IntoResponse;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::played::{Played, key};
use super::{
    Answer, Failure, Library, NO_SCENE, Place, blocking, deleted, ids, json_file, not_found,
};
use crate::events;
use crate::stage::Scene;
use crate::store::NAME_MAX;
use crate::work::{slug, unique};

impl<S: Send + Sync> FromRequestParts<S> for Place {
    type Rejection = RawPathParamsRejection;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let params = RawPathParams::from_request_parts(parts, state).await?;
        let track = params.iter().find(|(key, _)| *key == "track");
        Ok(track.map_or(Self::Free, |(_, track)| Self::Track(track.to_owned())))
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct SceneId {
    scene: String,
}

pub(crate) async fn get(
    State(library): State<Arc<Library>>,
    place: Place,
    Path(SceneId { scene: id }): Path<SceneId>,
) -> Answer {
    let scene = blocking(move || library.scene(&place, &id)).await?;
    Ok(Json(scene).into_response())
}

pub(crate) async fn put(
    State(library): State<Arc<Library>>,
    place: Place,
    Path(SceneId { scene: id }): Path<SceneId>,
    Json(scene): Json<Scene>,
) -> Answer {
    scene.check().map_err(|e| Failure::Invalid(e.to_string()))?;
    place.fit(&scene)?;
    let saved = blocking(move || {
        let (dir, track) = library.home(&place)?;
        let path = Library::scene_path(&dir, &id)?;
        let fits = library.fit_in(&scene, track);
        let writer = library.writer();
        if !path.exists() {
            return Err(Failure::NotFound(NO_SCENE));
        }
        same_mode(&path, &scene)?;
        fits?;
        json_file(&path, &scene)?;
        drop(writer);
        library.saved(&place, &id, &scene);
        Ok(scene)
    })
    .await?;
    Ok(events::changed(
        Json(saved).into_response(),
        vec!["library"],
    ))
}

/// A scene that does not load takes any mode.
fn same_mode(path: &FsPath, scene: &Scene) -> Result<(), Failure> {
    match read::<Scene>(path) {
        Ok(old) if old.mode != scene.mode => Err(Failure::Conflict(
            "mode: the mode of a scene is fixed at its creation".to_owned(),
        )),
        _ => Ok(()),
    }
}

/// The body is a scene, `{ "name", "room", "mode" }` for an empty scene, or
/// `{ "from": "<scene id>" }` and an optional `name` for a copy.
fn scene_of(library: &Library, place: &Place, mut body: Value) -> Result<Scene, Failure> {
    let Some(fields) = body.as_object_mut() else {
        return Err(Failure::Invalid("expected an object".to_owned()));
    };
    if let Some(from) = fields.remove("from") {
        let from = from
            .as_str()
            .ok_or_else(|| Failure::Invalid("`from` must be a scene id".to_owned()))?;
        let mut scene = library.scene(place, from)?;
        scene.favorite = false;
        if let Some(name) = fields
            .remove("name")
            .and_then(|n| n.as_str().map(str::to_owned))
        {
            scene.name = name;
        }
        if !fields.is_empty() {
            return Err(Failure::Invalid(
                "a copy takes `from` and `name` only".to_owned(),
            ));
        }
        return Ok(scene);
    }
    fields.entry("version").or_insert(json!(1));
    serde_json::from_value(body).map_err(|e| Failure::Invalid(e.to_string()))
}

pub(crate) async fn create(
    State(library): State<Arc<Library>>,
    place: Place,
    Json(body): Json<Value>,
) -> Answer {
    let (id, scene) = blocking::<_, Failure>(move || {
        let mut scene = scene_of(&library, &place, body)?;
        scene.name = scene.name.trim().chars().take(NAME_MAX).collect();
        scene.check().map_err(|e| Failure::Invalid(e.to_string()))?;
        place.fit(&scene)?;
        let (dir, track) = library.home(&place)?;
        library.fit_in(&scene, track)?;
        let _writer = library.writer();
        let id = unique(&slug(&scene.name, "scene"), |id| {
            Library::scene_path(&dir, id).is_ok_and(|path| path.exists())
        });
        json_file(&Library::scene_path(&dir, &id)?, &scene)?;
        Ok((id, scene))
    })
    .await?;
    let answer = (
        StatusCode::CREATED,
        Json(json!({ "id": id, "scene": scene })),
    );
    Ok(events::changed(answer.into_response(), vec!["library"]))
}

pub(crate) async fn remove(
    State(library): State<Arc<Library>>,
    place: Place,
    Path(SceneId { scene: id }): Path<SceneId>,
) -> Answer {
    let gone = id.clone();
    blocking(move || {
        let dir = library.scene_dir(&place)?;
        let path = Library::scene_path(&dir, &id)?;
        if !path.exists() {
            return Err(Failure::NotFound(NO_SCENE));
        }
        library.discard(&path)?;
        library.forget_played(&place, &id);
        Ok(())
    })
    .await?;
    Ok(deleted(&gone))
}

impl Library {
    /// A scene or a track that does not load names no room.
    pub(crate) fn room_scenes(&self, room: &str) -> Result<Vec<(Place, String)>, Failure> {
        let free = match self.root() {
            Ok(dir) => dir,
            Err(Failure::NotFound(_)) => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut places = vec![(Place::Free, free)];
        for track in ids(&self.tracks()?, None)? {
            if let Ok((dir, _)) = self.track(&track) {
                places.push((Place::Track(track), dir));
            }
        }
        let mut found = Vec::new();
        for (place, dir) in places {
            for id in ids(&dir.join("scenes"), Some("json"))? {
                let named = Library::scene_path(&dir, &id)
                    .and_then(|path| read::<Scene>(&path))
                    .is_ok_and(|scene| scene.room == room);
                if named {
                    found.push((place.clone(), id));
                }
            }
        }
        Ok(found)
    }

    pub(crate) fn discard_scene(&self, place: &Place, id: &str) -> Result<(), Failure> {
        self.discard(&Library::scene_path(&self.scene_dir(place)?, id)?)
    }
}

/// A file that does not exist gives [`Failure::NotFound`].
pub(crate) fn read<T: DeserializeOwned>(path: &FsPath) -> Result<T, Failure> {
    let text = fs::read(path).map_err(|e| not_found(e, NO_SCENE))?;
    serde_json::from_slice(&text).map_err(|e| Failure::Invalid(format!("the scene: {e}")))
}

pub(crate) fn entries(place: &Place, dir: &FsPath, played: &Played) -> Vec<Value> {
    ids(&dir.join("scenes"), Some("json"))
        .unwrap_or_default()
        .into_iter()
        .map(|id| {
            // A full parse: a scene that does not load shows its error.
            let read = Library::scene_path(dir, &id).and_then(|path| read::<Scene>(&path));
            match read {
                Ok(scene) => {
                    let mut entry = json!({ "id": id, "name": scene.name, "room": scene.room,
                        "mode": scene.mode, "favorite": scene.favorite,
                        "played": played.get(&key(place, &id)), "error": null });
                    if let Some(fields) = entry.as_object_mut()
                        && *place == Place::Free
                    {
                        fields.insert("duration".to_owned(), json!(scene.duration));
                    }
                    entry
                }
                Err(error) => json!({ "id": id, "name": null, "room": null,
                    "error": error.message() }),
            }
        })
        .collect()
}
