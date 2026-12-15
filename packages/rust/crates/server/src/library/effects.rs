//! A module takes the `id` of its manifest: a layer names `<module>/<effect>`.

use std::fs;
use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use serde::Deserialize;
use serde_json::json;

use super::{Answer, EFFECT, Failure, Library, blocking, deleted};
use crate::events;
use crate::work::is_id;

const NO_MODULE: &str = "there is no effect module with this id";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Replace {
    #[serde(default)]
    replace: bool,
}

/// The body is the text of the `.luau` script.
pub(crate) async fn import(
    State(library): State<Arc<Library>>,
    Query(query): Query<Replace>,
    body: Bytes,
) -> Answer {
    let saved = Arc::clone(&library);
    let module = blocking(move || {
        let module = saved.load(&body).map_err(Failure::Invalid)?;
        let id = module.id().to_owned();
        let path = Library::module_file(&saved.effects()?, &id);
        let writer = saved.writer();
        if path.exists() && !query.replace {
            return Err(Failure::Conflict(format!(
                "a module with the id `{id}` exists: import it with `replace` to replace it"
            )));
        }
        crate::storage::write(&path, &body, false)?;
        drop(writer);
        saved.modules_changed();
        Ok(module)
    })
    .await?;
    let answer = (
        StatusCode::CREATED,
        Json(json!({ "id": module.id(), "manifest": module.manifest() })),
    );
    Ok(events::changed(answer.into_response(), vec!["library"]))
}

fn module_path(library: &Library, id: &str) -> Result<std::path::PathBuf, Failure> {
    if !is_id(id) {
        return Err(Failure::NotFound(NO_MODULE));
    }
    let path = Library::module_file(&library.effects()?, id);
    if path.is_file() {
        Ok(path)
    } else {
        Err(Failure::NotFound(NO_MODULE))
    }
}

pub(crate) async fn export(State(library): State<Arc<Library>>, Path(id): Path<String>) -> Answer {
    let name = format!("attachment; filename=\"{id}.{EFFECT}\"");
    let bytes = blocking::<_, Failure>(move || Ok(fs::read(module_path(&library, &id)?)?)).await?;
    let headers = [
        (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_owned()),
        (header::CONTENT_DISPOSITION, name),
    ];
    Ok((headers, bytes).into_response())
}

pub(crate) async fn remove(State(library): State<Arc<Library>>, Path(id): Path<String>) -> Answer {
    let gone = id.clone();
    blocking(move || {
        library.discard(&module_path(&library, &id)?)?;
        library.modules_changed();
        Ok::<_, Failure>(())
    })
    .await?;
    Ok(deleted(&gone))
}
