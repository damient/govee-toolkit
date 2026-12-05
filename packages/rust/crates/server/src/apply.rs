use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use govee_toolkit::{
    Applied, Args, DeviceId, Devices, Drawing, Error, Filter, Outcome, Painting, Resolution,
    Supported, Verb,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::devices::{MODE, Sdk};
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
#[serde(untagged)]
pub(crate) enum Zones {
    Listed(Listed),
    Every(Every),
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Listed {
    /// Zero-based.
    zones: Vec<u16>,
    color: Hex,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Every {
    /// As many as `features.segments`.
    colors: Vec<Hex>,
}

impl Zones {
    fn is_empty(&self) -> bool {
        match self {
            Self::Listed(listed) => listed.zones.is_empty(),
            Self::Every(every) => every.colors.is_empty(),
        }
    }

    fn painting(self, gradient: bool) -> Painting {
        let (zones, colors, resolution) = match self {
            Self::Listed(Listed { zones, color }) => {
                (Some(zones), vec![color.rgb()], Resolution::default())
            }
            Self::Every(Every { colors }) => {
                // An exact count: the mask spreads no color.
                let count = u16::try_from(colors.len()).unwrap_or(u16::MAX);
                let colors = colors.iter().map(Hex::rgb).collect();
                (None, colors, Resolution::Exact(count))
            }
        };
        Painting {
            zones,
            colors,
            resolution,
            gradient,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Apply {
    ids: Vec<String>,
    power: Option<bool>,
    brightness: Option<i64>,
    color: Option<Hex>,
    /// In kelvin.
    color_temp: Option<i64>,
    segment: Option<Zones>,
    /// With `segment`, the paint carries it, and `None` sets it off.
    gradient: Option<bool>,
    /// A name or a code of the cached scene library of each model.
    scene: Option<String>,
    /// With `scene`, the turn of its colors in degrees: a `hue` of its
    /// `tones`.
    hue: Option<u16>,
    /// One color per LED of the `draw` entry, sent after the other changes.
    draw: Option<Vec<Hex>>,
    music: Option<MusicChange>,
}

impl Apply {
    fn verbs(self) -> Vec<Verb> {
        let mut verbs = Vec::new();
        verbs.extend(self.power.map(Verb::Power));
        verbs.extend(self.brightness.map(Verb::Brightness));
        verbs.extend(self.color.map(|hex| Verb::Color(hex.rgb())));
        verbs.extend(self.color_temp.map(Verb::ColorTemp));
        match self.segment {
            Some(segment) => verbs.push(Verb::Segment(
                segment.painting(self.gradient.unwrap_or(false)),
            )),
            None => verbs.extend(self.gradient.map(Verb::Gradient)),
        }
        verbs.extend(self.scene.map(|scene| match self.hue {
            Some(hue) if hue != 0 => Verb::SceneHue(scene, hue),
            _ => Verb::Scene(scene),
        }));
        verbs.extend(self.music.map(|music| music.verb()));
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
    if body.segment.as_ref().is_some_and(Zones::is_empty) {
        return refuse(StatusCode::BAD_REQUEST, "`segment` names no zone");
    }
    if body.hue.is_some() && body.scene.is_none() {
        return refuse(StatusCode::BAD_REQUEST, "`hue` needs a `scene`");
    }
    let ids: Vec<DeviceId> = body.ids.iter().map(DeviceId::new).collect();
    if body.draw.as_ref().is_some_and(Vec::is_empty) {
        return refuse(StatusCode::BAD_REQUEST, "`draw` is empty");
    }
    let drawing: Option<Arc<[Hex]>> = body.draw.take().map(Into::into);
    let colors: Option<Vec<[u8; 3]>> = drawing
        .as_ref()
        .map(|draw| draw.iter().map(Hex::rgb).collect());
    let change = serde_json::to_value(&body).unwrap_or(Value::Null);
    let scene = body.scene.clone();
    let music = body.music.as_ref().map(|music| music.effect);
    let verbs = body.verbs();
    if verbs.is_empty() && colors.is_none() {
        return refuse(StatusCode::BAD_REQUEST, "the request changes nothing");
    }
    let solid = verbs.iter().any(Verb::repaints);
    let behind = !verbs.is_empty();
    let applied = async {
        let govee = sdk.get().await?;
        let devices = govee.devices(Filter::ids(ids.clone()), Some(MODE)).await?;
        let applied = devices.apply(verbs).await;
        let drawn = match &colors {
            Some(colors) => draw_each(&devices, &applied, colors, behind).await,
            None => Vec::new(),
        };
        govee_toolkit::Result::Ok((applied, drawn))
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
        (None, Some(scene), _, _) => Some(Some(Look::Scene(scene))),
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

/// `effect` sets `drawing`, `scene` and `music`: `null` for the one that the
/// light stopped showing.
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
        fields.insert("music".to_owned(), Look::music(look.as_ref()));
    }
    Value::Object(fields)
}

/// A member that failed a verb gets `Ok`: `applied` holds its failure.
/// `behind`: the drawing follows the verbs of `applied`, so it waits the
/// command gap of each device.
async fn draw_each(
    devices: &Devices<'_>,
    applied: &Applied,
    colors: &[[u8; 3]],
    behind: bool,
) -> Vec<Outcome<()>> {
    let cells: Vec<u16> = (0..u16::try_from(colors.len()).unwrap_or(u16::MAX)).collect();
    let args = Args::new();
    let drawing = Drawing {
        cells: Some(&cells),
        colors,
        resolution: Resolution::default(),
        args: &args,
    };
    let skip: Vec<&DeviceId> = applied.failures().map(|(id, _)| id).collect();
    devices
        .each(|handle| {
            let skipped = skip.contains(&handle.id());
            async move {
                if skipped {
                    return Ok(());
                }
                if behind {
                    tokio::time::sleep(handle.command_gap()?).await;
                }
                handle.draw(&drawing).await.map(drop)
            }
        })
        .await
}
