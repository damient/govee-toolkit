//! `DreamView`: the colors of the screen or of the sound, streamed to the
//! lights over `lan`. `docs/dreamview.md` is the contract. While `DreamView` is
//! on, it owns every light: [`guard`] refuses the routes that send to one.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use govee_toolkit::DeviceId;
use serde::Serialize;
use serde_json::json;

use crate::events::Events;
use crate::stage::RoomPixels;
use crate::{autopilot, devices, facts, player, rooms, stages};

mod browser;
#[cfg(feature = "capture")]
mod capture;
mod color;
mod commands;
mod effects;
mod engine;
mod guard;
mod preview;
mod rig;
mod routes;
mod run;
mod screen;
mod settings;
mod source;

#[cfg(test)]
mod browser_tests;
#[cfg(test)]
mod commands_tests;
#[cfg(test)]
mod effects_tests;
#[cfg(test)]
mod rig_tests;
#[cfg(test)]
mod screen_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod stub;
#[cfg(test)]
mod tests;

use engine::Spread;
pub(crate) use guard::guard;
use rig::Light;
pub(crate) use rig::{Hardware, Rig};
pub(crate) use routes::routes;
use screen::{Mapper, ScreenBox, Target};
pub(crate) use settings::Settings;
use settings::{Mapping, Mode, MusicMapping};
use source::{Analysis, Image};
pub(crate) use source::{Sources, system};

use crate::sync::lock;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum State {
    #[default]
    Off,
    Starting,
    On,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Fault {
    pub(crate) code: String,
    pub(crate) message: String,
}

impl Fault {
    pub(crate) fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_owned(),
            message: message.into(),
        }
    }
}

impl From<source::CaptureError> for Fault {
    fn from(error: source::CaptureError) -> Self {
        Self::new(error.code(), error.message)
    }
}

/// The body of `GET /api/dreamview` and of the `dreamview` event.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub(crate) struct Status {
    pub(crate) state: State,
    pub(crate) mode: Mode,
    pub(crate) lights: Vec<Light>,
    pub(crate) fault: Option<Fault>,
}

/// What the engine shows the preview: the last input and the last colors.
#[derive(Debug, Clone, Default)]
pub(crate) struct View {
    pub(crate) screen: Option<Arc<Image>>,
    pub(crate) analysis: Option<Analysis>,
    pub(crate) lights: BTreeMap<String, Vec<[u8; 3]>>,
}

/// What the routes and the engine share.
#[derive(Debug)]
pub(crate) struct Shared {
    status: Mutex<Status>,
    view: Mutex<View>,
    /// From the start to the stop: [`guard`] reads it on each request.
    owned: AtomicBool,
    events: Events,
}

impl Shared {
    fn new(events: Events) -> Self {
        Self {
            status: Mutex::new(Status::default()),
            view: Mutex::new(View::default()),
            owned: AtomicBool::new(false),
            events,
        }
    }

    pub(crate) fn owned(&self) -> bool {
        self.owned.load(Ordering::Acquire)
    }

    fn own(&self, on: bool) {
        self.owned.store(on, Ordering::Release);
    }

    pub(crate) fn status(&self) -> Status {
        lock(&self.status).clone()
    }

    pub(crate) fn view(&self) -> View {
        lock(&self.view).clone()
    }

    pub(crate) fn set_view(&self, change: impl FnOnce(&mut View)) {
        change(&mut lock(&self.view));
    }

    /// Publishes the `dreamview` event when the status changes.
    pub(crate) fn update(&self, change: impl FnOnce(&mut Status)) {
        let mut status = lock(&self.status);
        let before = status.clone();
        change(&mut status);
        if *status == before {
            return;
        }
        let event = serde_json::to_value(&*status).unwrap_or_else(|_| json!({}));
        drop(status);
        self.events.publish("dreamview", event, None);
    }
}

/// What a mapping reads beside the settings.
#[derive(Debug)]
pub(crate) struct Context {
    pub(crate) rooms: Arc<rooms::Store>,
    pub(crate) stages: Arc<stages::Store>,
    pub(crate) sdk: Arc<devices::Sdk>,
}

impl Context {
    fn devices(&self, room: &str) -> Result<Vec<DeviceId>, Fault> {
        self.rooms
            .get()
            .devices(room)
            .ok_or_else(|| Fault::new("room", format!("there is no room `{room}`")))
    }

    fn room(&self, room: &str) -> Result<(RoomPixels, Option<ScreenBox>), Fault> {
        let devices = self.devices(room)?;
        let layouts = self.stages.get();
        let stage = layouts
            .stage(room)
            .ok_or_else(|| Fault::new("room", "this room has no 3D layout"))?;
        let lights = facts::room(&devices, &self.sdk.skus());
        Ok((RoomPixels::build(stage, &lights), ScreenBox::of(stage)))
    }

    /// Keeps the lights of the room of the settings. No room keeps every
    /// light.
    ///
    /// # Errors
    ///
    /// A fault `room` when `rooms.json` has no such room.
    pub(crate) fn keep_room(
        &self,
        settings: &Settings,
        lights: &mut Vec<Light>,
    ) -> Result<(), Fault> {
        let Some(room) = &settings.room else {
            return Ok(());
        };
        let members = self.devices(room)?;
        lights.retain(|light| members.iter().any(|id| id.as_str() == light.device));
        Ok(())
    }

    /// The mapping of the screen mode.
    pub(crate) fn mapper(&self, settings: &Settings, targets: &[Target]) -> Result<Mapper, Fault> {
        let screen = &settings.screen;
        match (screen.mapping, &settings.room) {
            (Mapping::Grid, _) => Ok(Mapper::grid(&screen.grid, targets)),
            (Mapping::Room, Some(room)) => {
                let (pixels, screen) = self.room(room)?;
                Ok(Mapper::room(&pixels, screen, targets))
            }
            (Mapping::Room, None) => Err(Fault::new("room", "choose a room for the mapping")),
        }
    }

    /// The mapping of the music mode. `None`: each light runs the effect.
    pub(crate) fn spread(
        &self,
        settings: &Settings,
        targets: &[Target],
    ) -> Result<Option<Spread>, Fault> {
        let music = &settings.music;
        match (music.mapping, &settings.room) {
            (MusicMapping::Lights, _) => Ok(None),
            (MusicMapping::Room, Some(room)) => {
                let (pixels, _) = self.room(room)?;
                let by_light = music.effect.by_beat();
                let spread = Spread::room(&pixels, music.direction, targets, by_light);
                Ok(Some(spread))
            }
            (MusicMapping::Room, None) => Err(Fault::new("room", "choose a room for the mapping")),
        }
    }
}

/// `DreamView` in the server: the settings, the sources, the lights, and the
/// run in progress.
#[derive(Debug)]
pub(crate) struct DreamView {
    pub(crate) settings: Arc<settings::Store>,
    pub(crate) sources: Arc<dyn Sources>,
    pub(crate) rig: Arc<dyn Rig>,
    pub(crate) shared: Arc<Shared>,
    pub(crate) context: Arc<Context>,
    pub(crate) players: Arc<player::Players>,
    pub(crate) autopilot: Arc<autopilot::Autopilot>,
    /// The screen that a browser sends, for the display `browser`.
    pub(crate) browser: Arc<browser::Relay>,
    /// Held across a start or a stop, so that the two never mix.
    run: tokio::sync::Mutex<Option<run::Running>>,
}

/// What [`DreamView::new`] takes.
#[derive(Debug)]
pub(crate) struct Parts {
    pub(crate) settings: Arc<settings::Store>,
    pub(crate) sources: Arc<dyn Sources>,
    pub(crate) rig: Arc<dyn Rig>,
    pub(crate) events: Events,
    pub(crate) context: Context,
    pub(crate) players: Arc<player::Players>,
    pub(crate) autopilot: Arc<autopilot::Autopilot>,
}

impl DreamView {
    pub(crate) fn new(parts: Parts) -> Self {
        let browser = Arc::new(browser::Relay::default());
        Self {
            settings: parts.settings,
            sources: Arc::new(browser::WithBrowser::new(
                parts.sources,
                Arc::clone(&browser),
            )),
            rig: parts.rig,
            shared: Arc::new(Shared::new(parts.events)),
            context: Arc::new(parts.context),
            players: parts.players,
            autopilot: parts.autopilot,
            browser,
            run: tokio::sync::Mutex::new(None),
        }
    }

    /// While off, the lights are the ones that `settings.lights` can pick:
    /// every light that takes colors over `lan`, and each light that
    /// `settings.lights` names.
    pub(crate) async fn status(&self) -> Status {
        let mut status = self.shared.status();
        if status.state == State::Off {
            let settings = self.settings.get();
            status.mode = settings.mode;
            let mut lights = self.rig.lights(&[]).await.unwrap_or_default();
            for light in self.rig.lights(&settings.lights).await.unwrap_or_default() {
                if !lights.iter().any(|known| known.device == light.device) {
                    lights.push(light);
                }
            }
            if self.context.keep_room(&settings, &mut lights).is_err() {
                lights.clear();
            }
            status.lights = lights;
        }
        status
    }
}

pub(crate) type Store = settings::Store;

/// The capture and the lights of `DreamView`. The tests give their own.
#[derive(Debug)]
pub(crate) struct Capture {
    pub(crate) sources: Arc<dyn Sources>,
    /// `None` streams to the lights of the SDK.
    pub(crate) rig: Option<Arc<dyn Rig>>,
}

impl Capture {
    pub(crate) fn system() -> Self {
        Self {
            sources: system(),
            rig: None,
        }
    }
}
