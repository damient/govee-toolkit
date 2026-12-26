use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, post};
use axum::{Extension, Json};
use govee_toolkit::{DeviceId, Error, Supported, Verb};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::autopilot::Part;
use crate::change::{self, Set};
use crate::devices::Sdk;
use crate::events::{self, Events};
use crate::fade::{self, Want};
use crate::fault::failed;
use crate::music::MusicChange;
use crate::player::{Hold, Players};
use crate::shown::Look;
use crate::studio::Hex;
use crate::{refuse, server};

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
    #[serde(default, skip_serializing_if = "Transition::is_none")]
    transition: Transition,
}

/// `true` takes the `transition_ms` of `server.json`. A number is milliseconds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged)]
pub(crate) enum Transition {
    Server(bool),
    Ms(u16),
    #[default]
    #[serde(skip)]
    None,
}

impl Transition {
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "the signature of `skip_serializing_if`"
    )]
    const fn is_none(&self) -> bool {
        matches!(*self, Self::None | Self::Server(false))
    }

    fn time(self, server: &server::Store) -> Duration {
        let ms = match self {
            Self::Server(true) => server.get().settings.transition_ms,
            Self::Ms(ms) => ms,
            Self::Server(false) | Self::None => 0,
        };
        Duration::from_millis(u64::from(ms))
    }
}

/// `flatten` would pass `ids` to the `deny_unknown_fields` of [`Set`].
impl TryFrom<Map<String, Value>> for Apply {
    type Error = serde_json::Error;

    fn try_from(mut fields: Map<String, Value>) -> Result<Self, Self::Error> {
        let ids = fields
            .remove("ids")
            .ok_or_else(|| serde::de::Error::missing_field("ids"))?;
        let music = fields.remove("music").filter(|music| !music.is_null());
        let transition = fields
            .remove("transition")
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default();
        if let Transition::Ms(ms) = transition
            && ms > crate::fade::MAX_MS
        {
            return Err(serde::de::Error::custom(format!(
                "`transition` takes 0 to {} ms",
                crate::fade::MAX_MS
            )));
        }
        Ok(Self {
            transition,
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
        "error": error.map(|error| {
            json!({ "code": error.code(), "message": error.to_string(), "offline": error.is_offline() })
        }),
    })
}

/// One outcome per device, in the order of `ids`. When a device fails, the
/// others go ahead.
pub(crate) async fn apply(
    State(sdk): State<Arc<Sdk>>,
    Extension(events): Extension<Events>,
    Extension((server, players)): Extension<(Arc<server::Store>, Arc<Players>)>,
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
    let music = body.music.clone();
    let paint = body
        .set
        .segment
        .clone()
        .map(|zones| (zones, body.set.gradient.unwrap_or(false)));
    let verbs = body.verbs();
    if verbs.is_empty() && colors.is_none() {
        return refuse(StatusCode::BAD_REQUEST, "the request changes nothing");
    }
    let solid = verbs.iter().any(Verb::repaints);
    let claim = claimed(&body, colors.is_some(), events::client(&headers));
    if let Some(hold) = claim {
        // A stream that closes here puts back the color from before the scene.
        for closing in players.claim(&ids, hold) {
            closing.await.ok();
        }
    }
    let sent = match deliver(&sdk, &server, &ids, &body, verbs, colors).await {
        Ok(sent) => sent,
        Err(error) => {
            if claim.is_some() {
                players.unclaim(&ids.iter().collect::<Vec<_>>());
            }
            return failed(&error);
        }
    };
    let errors: Vec<(&DeviceId, &Error)> = sent
        .iter()
        .flat_map(|(applied, drawn)| {
            let drawn = drawn
                .iter()
                .filter_map(|done| done.result.as_ref().err().map(|error| (&done.id, error)));
            applied.failures().chain(drawn)
        })
        .collect();
    let effect = match (drawing, scene, music, paint) {
        (Some(drawing), ..) => Effect::Set(Look::Drawing(drawing)),
        (None, Some((scene, hue)), ..) => Effect::Set(Look::Scene(scene, hue)),
        (None, None, Some(music), _) => Effect::Set(Look::Music(music)),
        (None, None, None, Some((zones, gradient))) => Effect::Paint(zones, gradient),
        (None, None, None, None) if solid => Effect::Clear,
        (None, None, None, None) => Effect::Keep,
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
                    Effect::Set(look) => sdk.shown().set(id, look.clone()),
                    Effect::Paint(zones, gradient) => {
                        let look = Look::painted(sdk.shown().get(id), zones, *gradient);
                        sdk.shown().set(id, look);
                    }
                    Effect::Clear => sdk.shown().clear(id),
                    Effect::Keep => {}
                }
            }
            outcome(id, error)
        })
        .collect();
    if claim.is_some() {
        let missed: Vec<&DeviceId> = ids.iter().filter(|id| !taken.contains(id)).collect();
        players.unclaim(&missed);
    }
    if !taken.is_empty() {
        let mut event = applied_event(change, &taken, &effect, events::origin(&headers));
        if let (Effect::Paint(..), Some(fields)) = (&effect, event.as_object_mut()) {
            fields.insert("zones".to_owned(), painted(&sdk, &taken));
        }
        events.publish("applied", event, events::client(&headers));
    }
    Json(json!({ "devices": devices })).into_response()
}

type Sent = (govee_toolkit::Applied, Vec<govee_toolkit::Outcome<()>>);

/// `None` when every light took a transition.
async fn deliver(
    sdk: &Arc<Sdk>,
    server: &server::Store,
    ids: &[DeviceId],
    body: &Apply,
    verbs: Vec<Verb>,
    colors: Option<Vec<[u8; 3]>>,
) -> Result<Option<Sent>, Error> {
    for id in ids {
        sdk.fades().stop(id);
    }
    let time = body.transition.time(server);
    let faded = if time.is_zero() {
        Vec::new()
    } else {
        let want = Want::of(verbs.clone(), colors.clone());
        fade::launch(sdk, ids, &want, time).await
    };
    let now: Vec<DeviceId> = ids
        .iter()
        .filter(|id| !faded.contains(id))
        .cloned()
        .collect();
    if now.is_empty() {
        return Ok(None);
    }
    let govee = sdk.get().await?;
    // A transition that this change stopped can have sent a command just now.
    sdk.fades().settle(&govee, &now).await;
    let sent = change::send(&govee, now.clone(), verbs, colors.as_deref()).await;
    sdk.fades().sent(&now);
    let sent = sent?;
    fade::resume(sdk, &govee, &now, &body.set, &sent.0).await;
    Ok(Some(sent))
}

pub(crate) fn route(server: &Arc<server::Store>, players: &Arc<Players>) -> MethodRouter<Arc<Sdk>> {
    post(apply).layer(Extension((Arc::clone(server), Arc::clone(players))))
}

/// The changes of Autopilot take nothing from a scene of the player.
fn claimed(body: &Apply, drawing: bool, client: Option<&str>) -> Option<Hold> {
    if client == Some(crate::autopilot::AUTOPILOT) {
        return None;
    }
    let set = &body.set;
    let look = drawing
        || set.color.is_some()
        || set.color_temp.is_some()
        || set.segment.is_some()
        || set.scene.is_some()
        || body.music.is_some();
    let parts = [
        (set.power.is_some(), Part::Power),
        (set.brightness.is_some(), Part::Brightness),
        (look, Part::Look),
    ];
    Part::hold(
        &parts
            .into_iter()
            .filter_map(|(on, part)| on.then_some(part))
            .collect(),
    )
}

/// By device ID: one paint gives each light other colors.
fn painted(sdk: &Sdk, taken: &[&DeviceId]) -> Value {
    let lights = taken.iter().map(|id| {
        let mut fields = serde_json::Map::new();
        Look::fields(sdk.shown().get(id).as_ref(), &mut fields);
        let zones = fields.remove("zones").unwrap_or(Value::Null);
        (id.to_string(), zones)
    });
    Value::Object(lights.collect())
}

enum Effect {
    Keep,
    Clear,
    Set(Look),
    Paint(crate::change::Zones, bool),
}

fn applied_event(
    change: Value,
    taken: &[&DeviceId],
    effect: &Effect,
    origin: Option<&str>,
) -> Value {
    let mut fields = match change {
        Value::Object(fields) => fields,
        _ => serde_json::Map::new(),
    };
    fields.retain(|_, value| !value.is_null());
    if let Some(origin) = origin {
        fields.insert("origin".to_owned(), json!(origin));
    }
    fields.insert(
        "ids".to_owned(),
        json!(taken.iter().map(ToString::to_string).collect::<Vec<_>>()),
    );
    match effect {
        Effect::Keep => {}
        Effect::Set(look) => Look::fields(Some(look), &mut fields),
        Effect::Clear | Effect::Paint(..) => Look::fields(None, &mut fields),
    }
    Value::Object(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_outcome_tells_an_absent_light_from_a_refusal() {
        let id = DeviceId::new("AA:BB");
        let absent = Error::NoModeAvailable {
            id: id.clone(),
            modes: vec![govee_toolkit::Mode::Lan],
        };
        let offline = |error| outcome(&id, Some(error)).pointer("/error/offline").cloned();
        assert_eq!(offline(&absent), Some(json!(true)));
        let refused = Error::Codec(govee_toolkit::codec::Error::UnknownSku { sku: "H0".into() });
        assert_eq!(offline(&refused), Some(json!(false)));
        assert_eq!(outcome(&id, None).get("error"), Some(&Value::Null));
    }
}
