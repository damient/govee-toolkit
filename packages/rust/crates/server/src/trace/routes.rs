//! `/trace/light` paints the hue scale over the LEDs of one light and holds
//! it. `/trace/detect` finds the spots of a photo. `/trace/solve` gives the
//! path. A failure carries a `code` that Studio explains.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{DefaultBodyLimit, Multipart, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use govee_toolkit::DeviceId;
use govee_toolkit::stream::reach;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Mutex;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use super::detect::{Params, Rgb, detect};
use super::hue;
use super::solve::{Ask, Fail, solve};
use crate::devices::{MODE, Sdk};
use crate::dreamview::{Hardware, LightState, Rig, Sink};

/// The scale goes off after this time, if Studio does not close it.
const HOLD: Duration = Duration::from_secs(600);
/// The scale is sent again at this period, so that the light keeps it.
const RESEND: Duration = Duration::from_secs(1);
/// A photo of 1600 pixels as JPEG, with room to spare.
const BODY_LIMIT: usize = 16 * 1024 * 1024;

struct Lit {
    device: String,
    sink: Box<dyn Sink>,
    colors: Vec<[u8; 3]>,
    since: Instant,
}

pub(crate) struct Tracer {
    sdk: Arc<Sdk>,
    hardware: Hardware,
    lit: Mutex<Option<Lit>>,
}

impl std::fmt::Debug for Tracer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tracer").finish_non_exhaustive()
    }
}

pub(crate) fn routes(sdk: &Arc<Sdk>) -> Router {
    let tracer = Arc::new(Tracer {
        sdk: Arc::clone(sdk),
        hardware: Hardware {
            sdk: Arc::clone(sdk),
        },
        lit: Mutex::new(None),
    });
    Router::new()
        .route("/trace/light", post(light).delete(dark))
        .route(
            "/trace/detect",
            post(find).layer(DefaultBodyLimit::max(BODY_LIMIT)),
        )
        .route("/trace/solve", post(path))
        .with_state(tracer)
}

fn coded(status: StatusCode, code: &str, error: &str) -> Response {
    (status, Json(json!({ "error": error, "code": code }))).into_response()
}

/// Full saturation and value.
// Each channel is 0 to 255 before the cast.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn rgb(hue: f64) -> [u8; 3] {
    let h = hue.rem_euclid(360.0) / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h.clamp(0.0, 5.0) as u8 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [r, g, b].map(|c: f64| (c * 255.0).round() as u8)
}

/// The hue counts to try, the most first: one per LED, then the zones that
/// one paint states. The stream refuses a count that its command cannot
/// carry, and the next count goes. Also gives the LED count of the unit.
async fn counts_of(sdk: &Sdk, id: &DeviceId) -> Option<(Vec<usize>, Option<usize>)> {
    let govee = sdk.get().await.ok()?;
    let config = sdk.config(&govee)?;
    let file = govee.catalog().device(config.sku_for(id)?).ok()?;
    let painted = reach(file, MODE)?;
    let native = file
        .capabilities
        .native_pixels()
        .and_then(|n| usize::try_from(n).ok());
    let mut counts: Vec<usize> = native
        .into_iter()
        .chain([painted.zones])
        .filter(|n| *n >= 2)
        .collect();
    counts.dedup();
    Some((counts, native))
}

#[derive(Debug, Deserialize)]
struct LightAsk {
    device: String,
    /// Each LED at a multiple of `every` shows white: a mark that the user
    /// finds on the real light. 0 or none shows no mark.
    #[serde(default)]
    every: u32,
}

const WHITE: [u8; 3] = [255, 255, 255];

/// The hue scale over `n` LEDs, with a white mark each `every` LEDs.
fn scale(n: u32, every: u32) -> Vec<[u8; 3]> {
    (0..n)
        .map(|k| {
            if every > 0 && k > 0 && k % every == 0 {
                WHITE
            } else {
                rgb(hue(k, n))
            }
        })
        .collect()
}

async fn light(State(tracer): State<Arc<Tracer>>, Json(ask): Json<LightAsk>) -> Response {
    close(&tracer).await;
    let no_stream = || {
        coded(
            StatusCode::CONFLICT,
            "trace_no_stream",
            "the light cannot show one color per zone over lan",
        )
    };
    let lights = match tracer
        .hardware
        .lights(std::slice::from_ref(&ask.device))
        .await
    {
        Ok(lights) => lights,
        Err(error) => return coded(StatusCode::SERVICE_UNAVAILABLE, "unreachable", &error),
    };
    let Some(mut found) = lights.into_iter().next() else {
        return coded(
            StatusCode::NOT_FOUND,
            "not_found",
            "there is no light with this id",
        );
    };
    let counts = counts_of(&tracer.sdk, &DeviceId::new(&ask.device)).await;
    let (LightState::Ok, Some((counts, leds))) =
        (found.state, counts.filter(|(c, _)| !c.is_empty()))
    else {
        return no_stream();
    };
    let mut opened = Err(String::new());
    for count in counts {
        found.zones = Some(count);
        opened = tracer.hardware.open(&found, 2.0).await;
        if opened.is_ok() {
            break;
        }
    }
    let sink = match opened {
        Ok(sink) => sink,
        Err(error) => return coded(StatusCode::SERVICE_UNAVAILABLE, "unreachable", &error),
    };
    let n = u32::try_from(sink.zones()).unwrap_or(0);
    if n < 2 {
        sink.close().await;
        return no_stream();
    }
    let colors = scale(n, ask.every);
    if let Err(error) = sink.send(&colors) {
        sink.close().await;
        return coded(StatusCode::SERVICE_UNAVAILABLE, "unreachable", &error);
    }
    *tracer.lit.lock().await = Some(Lit {
        device: ask.device.clone(),
        sink,
        colors,
        since: Instant::now(),
    });
    tokio::spawn(hold(Arc::clone(&tracer), ask.device));
    Json(json!({ "zones": n, "leds": leds, "every": ask.every })).into_response()
}

/// Sends the scale again until the light closes or [`HOLD`] ends.
async fn hold(tracer: Arc<Tracer>, device: String) {
    loop {
        tokio::time::sleep(RESEND).await;
        let mut lit = tracer.lit.lock().await;
        let Some(now) = lit.as_ref().filter(|l| l.device == device) else {
            return;
        };
        if now.since.elapsed() < HOLD && now.sink.send(&now.colors).is_ok() {
            continue;
        }
        if let Some(gone) = lit.take() {
            drop(lit);
            gone.sink.close().await;
        }
        return;
    }
}

async fn close(tracer: &Tracer) {
    let gone = tracer.lit.lock().await.take();
    if let Some(gone) = gone {
        gone.sink.close().await;
    }
}

async fn dark(State(tracer): State<Arc<Tracer>>) -> StatusCode {
    close(&tracer).await;
    StatusCode::NO_CONTENT
}

fn decode(bytes: &[u8]) -> Result<Rgb, String> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    let data = decoder.decode().map_err(|e| e.to_string())?;
    let info = decoder.info().ok_or("the photo has no header")?;
    let (width, height) = (usize::from(info.width), usize::from(info.height));
    if data.len() != width * height * 3 {
        return Err("the photo is not RGB".to_owned());
    }
    Ok(Rgb {
        width,
        height,
        data,
    })
}

async fn find(multipart: Multipart) -> Response {
    let photos = |error: &str| coded(StatusCode::BAD_REQUEST, "trace_photos", error);
    let (photo, params) = match read(multipart).await {
        Ok(parts) => parts,
        Err(error) => return photos(&error),
    };
    if let Err(error) = params.check() {
        return coded(StatusCode::BAD_REQUEST, "invalid", error);
    }
    let found = tokio::task::spawn_blocking(move || {
        let photo = decode(&photo)?;
        Ok::<_, String>(json!({
            "spots": detect(&photo, &params),
            "size": [photo.width, photo.height],
        }))
    })
    .await;
    match found {
        Ok(Ok(body)) => Json(body).into_response(),
        Ok(Err(error)) => photos(&error),
        Err(error) => crate::refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}

async fn read(mut multipart: Multipart) -> Result<(Vec<u8>, Params), String> {
    let (mut photo, mut params) = (None, None);
    while let Some(field) = multipart.next_field().await.map_err(|e| e.to_string())? {
        let name = field.name().unwrap_or_default().to_owned();
        let bytes = field.bytes().await.map_err(|e| e.to_string())?;
        match name.as_str() {
            "photo" => photo = Some(bytes.to_vec()),
            "params" => {
                params = Some(serde_json::from_slice::<Params>(&bytes).map_err(|e| e.to_string())?);
            }
            _ => {}
        }
    }
    match (photo, params) {
        (Some(photo), Some(params)) => Ok((photo, params)),
        _ => Err("expected the parts `photo` and `params`".to_owned()),
    }
}

async fn path(Json(ask): Json<Ask>) -> Response {
    match tokio::task::spawn_blocking(move || solve(&ask)).await {
        Ok(Ok(trace)) => Json(trace).into_response(),
        Ok(Err(Fail::Invalid(error))) => coded(StatusCode::BAD_REQUEST, "invalid", error),
        Err(error) => crate::refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string()),
    }
}
