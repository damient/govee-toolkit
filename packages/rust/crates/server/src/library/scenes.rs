//! The scene routes of `/api/library`: `tracks/{track}/scenes` for the
//! scenes of a track, `scenes` for the scenes with no track.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::{Value, json};

use super::{Answer, Failure, Library, NO_SCENE, Place, blocking, json_file};
use crate::events;
use crate::stage::Scene;
use crate::store::NAME_MAX;
use crate::work::{slug, unique};

pub(crate) async fn get(
    State(library): State<Arc<Library>>,
    Path((track, scene)): Path<(String, String)>,
) -> Answer {
    read(library, Place::Track(track), scene).await
}

pub(crate) async fn get_free(
    State(library): State<Arc<Library>>,
    Path(scene): Path<String>,
) -> Answer {
    read(library, Place::Free, scene).await
}

async fn read(library: Arc<Library>, place: Place, id: String) -> Answer {
    let scene = blocking(move || library.scene(&place, &id)).await?;
    Ok(Json(scene).into_response())
}

/// Replaces a scene that exists. A scene that a check refuses changes
/// nothing.
pub(crate) async fn put(
    State(library): State<Arc<Library>>,
    Path((track, id)): Path<(String, String)>,
    Json(scene): Json<Scene>,
) -> Answer {
    save(library, Place::Track(track), id, scene).await
}

pub(crate) async fn put_free(
    State(library): State<Arc<Library>>,
    Path(id): Path<String>,
    Json(scene): Json<Scene>,
) -> Answer {
    save(library, Place::Free, id, scene).await
}

async fn save(library: Arc<Library>, place: Place, id: String, scene: Scene) -> Answer {
    scene.check().map_err(|e| Failure::Invalid(e.to_string()))?;
    place.fit(&scene)?;
    let saved = blocking(move || {
        let dir = library.scene_dir(&place)?;
        let path = Library::scene_path(&dir, &id)?;
        let writer = library.writer();
        if !path.exists() {
            return Err(Failure::NotFound(NO_SCENE));
        }
        library.same_mode(&place, &id, &scene)?;
        library.fit_cues(&place, &scene)?;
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

/// The body is a scene, or `{ "name", "room", "mode" }` for an empty scene, or
/// `{ "from": "<scene id>" }` with an optional `name` for a copy. A scene
/// with no track also gives `duration`.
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
    Path(track): Path<String>,
    Json(body): Json<Value>,
) -> Answer {
    add(library, Place::Track(track), body).await
}

pub(crate) async fn create_free(
    State(library): State<Arc<Library>>,
    Json(body): Json<Value>,
) -> Answer {
    add(library, Place::Free, body).await
}

async fn add(library: Arc<Library>, place: Place, body: Value) -> Answer {
    let (id, scene) = blocking(move || {
        let mut scene = scene_of(&library, &place, body)?;
        scene.name = scene.name.trim().chars().take(NAME_MAX).collect();
        scene.check().map_err(|e| Failure::Invalid(e.to_string()))?;
        place.fit(&scene)?;
        library.fit_cues(&place, &scene)?;
        let dir = library.scene_dir(&place)?;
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
    Path((track, id)): Path<(String, String)>,
) -> Answer {
    discard(library, Place::Track(track), id).await
}

pub(crate) async fn remove_free(
    State(library): State<Arc<Library>>,
    Path(id): Path<String>,
) -> Answer {
    discard(library, Place::Free, id).await
}

async fn discard(library: Arc<Library>, place: Place, id: String) -> Answer {
    let deleted = id.clone();
    blocking(move || {
        let dir = library.scene_dir(&place)?;
        let path = Library::scene_path(&dir, &id)?;
        if !path.exists() {
            return Err(Failure::NotFound(NO_SCENE));
        }
        library.discard(&path)
    })
    .await?;
    let answer = Json(json!({ "deleted": deleted })).into_response();
    Ok(events::changed(answer, vec!["library"]))
}
