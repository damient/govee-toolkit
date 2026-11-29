//! The scene routes of `/api/library`.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use govee_toolkit_stage::Scene;
use serde_json::{Value, json};

use super::{Answer, Failure, Library, NO_SCENE, blocking, json_file};
use crate::events;
use crate::store::NAME_MAX;
use crate::work::{slug, unique};

pub(crate) async fn get(
    State(library): State<Arc<Library>>,
    Path((track, scene)): Path<(String, String)>,
) -> Answer {
    let scene = blocking(move || library.scene(&track, &scene)).await?;
    Ok(Json(scene).into_response())
}

/// Replaces a scene that exists. A scene that a check refuses changes
/// nothing.
pub(crate) async fn put(
    State(library): State<Arc<Library>>,
    Path((track, id)): Path<(String, String)>,
    Json(scene): Json<Scene>,
) -> Answer {
    scene.check().map_err(|e| Failure::Invalid(e.to_string()))?;
    let saved = blocking(move || {
        let (dir, _) = library.track(&track)?;
        let path = Library::scene_path(&dir, &id)?;
        let _writer = library.writer();
        if !path.exists() {
            return Err(Failure::NotFound(NO_SCENE));
        }
        json_file(&path, &scene)?;
        Ok(scene)
    })
    .await?;
    Ok(events::changed(
        Json(saved).into_response(),
        vec!["library"],
    ))
}

/// The body is a scene, or `{ "name", "room" }` for an empty scene, or
/// `{ "from": "<scene id>" }` with an optional `name` for a copy.
fn scene_of(library: &Library, track: &str, mut body: Value) -> Result<Scene, Failure> {
    let Some(fields) = body.as_object_mut() else {
        return Err(Failure::Invalid("expected an object".to_owned()));
    };
    if let Some(from) = fields.remove("from") {
        let from = from
            .as_str()
            .ok_or_else(|| Failure::Invalid("`from` must be a scene id".to_owned()))?;
        let mut scene = library.scene(track, from)?;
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
    let (id, scene) = blocking(move || {
        let mut scene = scene_of(&library, &track, body)?;
        scene.name = scene.name.trim().chars().take(NAME_MAX).collect();
        scene.check().map_err(|e| Failure::Invalid(e.to_string()))?;
        let (dir, _) = library.track(&track)?;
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
    let deleted = id.clone();
    blocking(move || {
        let (dir, _) = library.track(&track)?;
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
