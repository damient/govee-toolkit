use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use govee_toolkit::{DeviceId, Error, Supported, Verb};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::change::{self, Set};
use crate::devices::Sdk;
use crate::events::{self, Events};
use crate::fault::failed;
use crate::music::MusicChange;
use crate::refuse;
use crate::shown::Look;
use crate::studio::Hex;

pub(crate) fn features(supported: &Supported, sku: &str) -> Value {
    let segments = supported.segments.map(|segments| segments.zones);
    json!({
        "color": supported.color,
        "color_temp": supported.color_temp,
        "segments": segments,
        "gradient": segments.is_some() && supported.gradient,
        "draw": supported.draw.map(|cells| json!({ "cells": cells, "grid": supported.grid })),
        "scene": !supported.scene.is_empty() || supported.scene_builtin,
        "music": crate::music::features(supported, sku),
    })
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(try_from = "Map<String, Value>")]
pub(crate) struct Apply {
    ids: Vec<String>,
    #[serde(flatten)]
    set: Set,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    music: Option<MusicChange>,
}

/// `flatten` would pass `ids` to the `deny_unknown_fields` of [`Set`].
impl TryFrom<Map<String, Value>> for Apply {
    type Error = serde_json::Error;

    fn try_from(mut fields: Map<String, Value>) -> Result<Self, Self::Error> {
        let ids = fields
            .remove("ids")
            .ok_or_else(|| serde::de::Error::missing_field("ids"))?;
        let music = fields.remove("music").filter(|music| !music.is_null());
        Ok(Self {
            ids: serde_json::from_value(ids)?,
            music: music.map(serde_json::from_value).transpose()?,
            set: serde_json::from_value(Value::Object(fields))?,
        })
    }
}

impl Apply {
    fn verbs(&self) -> Vec<Verb> {
        let mut verbs = self.set.verbs();
        verbs.extend(self.music.as_ref().map(MusicChange::verb));
        verbs
    }
}

fn outcome(id: &DeviceId, error: Option<&Error>) -> Value {
    json!({
        "id": id.to_string(),
        "ok": error.is_none(),
        "error": error.map(|error| json!({ "code": error.code(), "message": error.to_string() })),
    })
}

/// One outcome per device, in the order of `ids`. When a device fails, the
/// others go ahead.
pub(crate) async fn apply(
    State(sdk): State<Arc<Sdk>>,
    Extension(events): Extension<Events>,
    headers: HeaderMap,
    Json(mut body): Json<Apply>,
) -> Response {
    if body.ids.is_empty() {
        return refuse(StatusCode::BAD_REQUEST, "`ids` is empty");
    }
    if let Some(refusal) = body.set.refusal() {
        return refuse(StatusCode::BAD_REQUEST, refusal);
    }
    let ids: Vec<DeviceId> = body.ids.iter().map(DeviceId::new).collect();
    let drawing: Option<Arc<[Hex]>> = body.set.draw.take().map(Into::into);
    let colors: Option<Vec<[u8; 3]>> = drawing
        .as_ref()
        .map(|draw| draw.iter().map(Hex::rgb).collect());
    let change = serde_json::to_value(&body).unwrap_or(Value::Null);
    let scene = body
        .set
        .scene
        .clone()
        .map(|scene| (scene, body.set.hue.unwrap_or(0)));
    let music = body.music.as_ref().map(|music| music.effect);
    let verbs = body.verbs();
    if verbs.is_empty() && colors.is_none() {
        return refuse(StatusCode::BAD_REQUEST, "the request changes nothing");
    }
    let solid = verbs.iter().any(Verb::repaints);
    let applied = async {
        let govee = sdk.get().await?;
        change::send(&govee, ids.clone(), verbs, colors.as_deref()).await
    }
    .await;
    let (applied, drawn) = match applied {
        Ok(answer) => answer,
        Err(error) => return failed(&error),
    };
    let drawn = drawn
        .iter()
        .filter_map(|done| done.result.as_ref().err().map(|error| (&done.id, error)));
    let errors: Vec<(&DeviceId, &Error)> = applied.failures().chain(drawn).collect();
    // `Some(None)`: a solid change replaces the drawing or the scene.
    let effect: Option<Option<Look>> = match (drawing, scene, music, solid) {
        (Some(drawing), _, _, _) => Some(Some(Look::Drawing(drawing))),
        (None, Some((scene, hue)), _, _) => Some(Some(Look::Scene(scene, hue))),
        (None, None, Some(music), _) => Some(Some(Look::Music(music))),
        (None, None, None, true) => Some(None),
        (None, None, None, false) => None,
    };
    let mut taken: Vec<&DeviceId> = Vec::new();
    let devices: Vec<Value> = ids
        .iter()
        .map(|id| {
            let error = errors
                .iter()
                .find(|(failed, _)| *failed == id)
                .map(|(_, error)| *error);
            if error.is_none() {
                taken.push(id);
                match &effect {
                    Some(Some(look)) => sdk.shown().set(id, look),
                    Some(None) => sdk.shown().clear(id),
                    None => {}
                }
            }
            outcome(id, error)
        })
        .collect();
    if !taken.is_empty() {
        events.publish(
            "applied",
            applied_event(change, &taken, effect.as_ref()),
            events::client(&headers),
        );
    }
    Json(json!({ "devices": devices })).into_response()
}

/// `effect` sets `drawing`, `scene`, `hue` and `music`: `null` for the ones
/// that the light stopped showing.
fn applied_event(change: Value, taken: &[&DeviceId], effect: Option<&Option<Look>>) -> Value {
    let mut fields = match change {
        Value::Object(fields) => fields,
        _ => serde_json::Map::new(),
    };
    fields.retain(|_, value| !value.is_null());
    fields.insert(
        "ids".to_owned(),
        json!(taken.iter().map(ToString::to_string).collect::<Vec<_>>()),
    );
    if let Some(look) = effect {
        fields.insert("drawing".to_owned(), Look::drawing(look.as_ref()));
        fields.insert("scene".to_owned(), Look::scene(look.as_ref()));
        fields.insert("hue".to_owned(), Look::hue(look.as_ref()));
        fields.insert("music".to_owned(), Look::music(look.as_ref()));
    }
    Value::Object(fields)
}
