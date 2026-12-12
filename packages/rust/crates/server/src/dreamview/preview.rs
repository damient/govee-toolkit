//! `GET /api/dreamview/preview`: about 10 messages per second while a
//! client is connected, `DreamView` on or off.

use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use serde::Deserialize;
use serde_json::{Value, json};

use super::color::hex;
use super::engine::{Feed, start_feed};
use super::settings::Mode;
use super::source::{Analysis, Image};
use super::{DreamView, State as Running};

const PERIOD: Duration = Duration::from_millis(100);

/// The capture rate of the preview feed: one frame per [`PERIOD`].
const PREVIEW_HZ: u32 = 10;

/// The width of the screen of a message, in pixels.
const WIDTH: u32 = 160;

#[derive(Debug, Default, Deserialize)]
struct Watch {
    #[serde(default)]
    watch: Vec<Watched>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Watched {
    Screen,
    Audio,
}

pub(crate) async fn upgrade(
    State(dreamview): State<Arc<DreamView>>,
    socket: WebSocketUpgrade,
) -> Response {
    socket.on_upgrade(move |socket| preview(socket, dreamview))
}

/// A capture of the preview. A failed start stays failed until a new
/// `watch`.
#[derive(Default)]
enum Slot {
    #[default]
    Idle,
    Failed,
    Running(Feed),
}

/// The captures that the preview starts while the engine does not feed it.
#[derive(Default)]
struct Own {
    screen: Slot,
    audio: Slot,
}

async fn preview(mut socket: WebSocket, dreamview: Arc<DreamView>) {
    let mut watch: Vec<Watched> = Vec::new();
    let mut own = Own::default();
    let mut ticker = tokio::time::interval(PERIOD);
    loop {
        tokio::select! {
            _ = ticker.tick() => {
                let message = frame(&dreamview, &watch, &mut own).await;
                if socket.send(Message::Text(message.to_string().into())).await.is_err() {
                    break;
                }
            }
            received = socket.recv() => match received {
                Some(Ok(Message::Text(text))) => {
                    if let Ok(asked) = serde_json::from_str::<Watch>(&text) {
                        watch = asked.watch;
                        own = Own::default();
                    }
                }
                Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                Some(Ok(_)) => {}
            },
        }
    }
}

/// The feed of the preview for `mode`, started at the first call.
async fn feed<'a>(slot: &'a mut Slot, dreamview: &DreamView, mode: Mode) -> Option<&'a Feed> {
    if matches!(slot, Slot::Idle) {
        let mut settings = super::Settings::clone(&dreamview.settings.get());
        settings.screen.grid.cols = WIDTH / 4;
        *slot = match start_feed(&dreamview.sources, mode, &settings, PREVIEW_HZ).await {
            Ok(feed) => Slot::Running(feed),
            Err(_) => Slot::Failed,
        };
    }
    match slot {
        Slot::Running(feed) => Some(feed),
        _ => None,
    }
}

async fn frame(dreamview: &DreamView, watch: &[Watched], own: &mut Own) -> Value {
    let status = dreamview.shared.status();
    let view = dreamview.shared.view();
    let on = status.state == Running::On;
    let engine = |mode: Mode| on && status.mode == mode;
    let mut screen = None;
    let mut analysis = None;
    if watch.contains(&Watched::Screen) {
        if engine(Mode::Screen) {
            own.screen = Slot::Idle;
            screen = view.screen.clone();
        } else if let Some(Feed::Screen(feed)) =
            feed(&mut own.screen, dreamview, Mode::Screen).await
        {
            screen = feed.latest().map(|frame| frame.image);
        }
    }
    if watch.contains(&Watched::Audio) {
        if engine(Mode::Music) {
            own.audio = Slot::Idle;
            analysis.clone_from(&view.analysis);
        } else if let Some(Feed::Audio(feed)) = feed(&mut own.audio, dreamview, Mode::Music).await {
            analysis = Some(feed.latest());
        }
    }
    let gain = super::effects::gain(dreamview.settings.get().music.sensitivity);
    let lights: serde_json::Map<String, Value> = if on {
        view.lights
            .iter()
            .map(|(device, colors)| {
                (
                    device.clone(),
                    json!(colors.iter().copied().map(hex).collect::<Vec<_>>()),
                )
            })
            .collect()
    } else {
        serde_json::Map::new()
    };
    json!({
        "screen": screen.map(|image| picture(&image)),
        "bands": analysis.as_ref().map(|a: &Analysis| heard(a, gain)),
        "level": analysis.as_ref().map(|a| a.level),
        "beats": analysis.as_ref().map(|a| a.beats),
        "lights": lights,
    })
}

/// The bands as the effects take them: times the gain of the sensitivity,
/// at most 1.
fn heard(analysis: &Analysis, gain: f32) -> Vec<f32> {
    analysis
        .bands
        .iter()
        .map(|band| (band * gain).clamp(0.0, 1.0))
        .collect()
}

/// At most [`WIDTH`] pixels wide, nearest pixel.
fn picture(image: &Image) -> Value {
    let (w, h) = (image.width.max(1), image.height);
    let width = w.min(WIDTH);
    let height = (u64::from(h) * u64::from(width) / u64::from(w)).max(1);
    let height = u32::try_from(height).unwrap_or(1);
    let mut rgb = Vec::with_capacity(width as usize * height as usize * 3);
    for y in 0..height {
        let sy = usize::try_from(u64::from(y) * u64::from(h) / u64::from(height)).unwrap_or(0);
        for x in 0..width {
            let sx = usize::try_from(u64::from(x) * u64::from(w) / u64::from(width)).unwrap_or(0);
            let at = (sy * w as usize + sx) * 3;
            rgb.extend_from_slice(image.rgb.get(at..at + 3).unwrap_or(&[0, 0, 0]));
        }
    }
    json!({ "width": width, "height": height, "rgb": base64(&rgb) })
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard base64 with padding.
pub(crate) fn base64(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk.first().copied().unwrap_or(0),
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
        let symbols = [18, 12, 6, 0].map(|shift| {
            let at = usize::try_from(n >> shift & 63).unwrap_or(0);
            ALPHABET.get(at).copied().map_or('=', char::from)
        });
        for (index, symbol) in symbols.into_iter().enumerate() {
            out.push(if index <= chunk.len() { symbol } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{Analysis, heard};
    use crate::dreamview::effects::gain;

    #[test]
    fn the_bands_follow_the_sensitivity() {
        let mut analysis = Analysis::default();
        if let Some(band) = analysis.bands.first_mut() {
            *band = 0.4;
        }
        let first = |sensitivity| heard(&analysis, gain(sensitivity)).first().copied();
        for (sensitivity, expected) in [(0, 0.1), (50, 0.4), (100, 1.0)] {
            let got = first(sensitivity).unwrap_or(f32::NAN);
            assert!((got - expected).abs() < 1e-6, "{sensitivity}: {got}");
        }
    }
}
