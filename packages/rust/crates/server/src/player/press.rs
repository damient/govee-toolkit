//! `POST /api/player/press`: a click on the card of a Stage scene.

use std::sync::Arc;

use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::inproc::{Api, Refused, at, of_player, running, stage_scene};
use crate::refuse;
use crate::share::Share;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Press {
    #[serde(default)]
    track: Option<String>,
    scene: String,
}

/// Outside the watch of Autopilot, which sees the requests that a press makes.
pub(crate) fn press_route(share: &Arc<Share>) -> Router {
    Router::new().route(
        "/player/press",
        post(press).layer(Extension(Arc::clone(share))),
    )
}

async fn press(
    Extension(share): Extension<Arc<Share>>,
    headers: HeaderMap,
    Json(press): Json<Press>,
) -> Response {
    let Some(api) = Api::of(&share, &headers) else {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "the server is starting");
    };
    match run(&api, press.track.as_deref(), &press.scene).await {
        Ok(player) => Json(player).into_response(),
        Err(Refused(status, error)) => refuse(status, &error),
    }
}

async fn run(api: &Api, track: Option<&str>, scene: &str) -> Result<Value, Refused> {
    let Some(player) = holder(api, track, scene).await? else {
        return stage_scene(api, track, scene).await;
    };
    let path = if at(&player, "state") == "playing" {
        "/player/pause"
    } else {
        "/player/play"
    };
    let device = at(&player, "device").as_str();
    api.post(&of_player(path, "device", device), json!({}))
        .await
}

/// The player that holds the scene. An active basic scene took its lights, so
/// a press then loads the scene again.
async fn holder(api: &Api, track: Option<&str>, scene: &str) -> Result<Option<Value>, Refused> {
    let list = api.get("/players").await?;
    let held = at(&list, "players").as_array().and_then(|players| {
        players.iter().find(|player| {
            running(player)
                && at(player, "scene").as_str() == Some(scene)
                && at(player, "track").as_str() == track
        })
    });
    let Some(held) = held else {
        return Ok(None);
    };
    let basic = api.get("/basic-scenes").await?;
    Ok(at(&basic, "active").is_null().then(|| held.clone()))
}
