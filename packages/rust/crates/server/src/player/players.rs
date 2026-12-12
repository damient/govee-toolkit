//! One player per audio output. The rooms with no output of their own share
//! the player of the default output, so one scene plays at a time on them.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Json;
use axum::response::{IntoResponse, Response};
use govee_toolkit::DeviceId;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use super::Player;
use super::engine::{Engine, Hold};
use crate::events::Events;
use crate::rooms;
use crate::stage::Scene;

/// The player that a request names. `device` wins over `room`. With
/// neither, the player of the default output.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Target {
    #[serde(default)]
    pub(crate) room: Option<String>,
    #[serde(default)]
    pub(crate) device: Option<String>,
}

#[derive(Debug)]
pub(crate) struct Players {
    engine: Arc<dyn Engine>,
    events: Events,
    rooms: Arc<rooms::Store>,
    /// By audio output. `None` is the default output.
    by_device: Mutex<BTreeMap<Option<String>, Arc<Player>>>,
}

impl Players {
    pub(crate) fn new(engine: Arc<dyn Engine>, events: Events, rooms: Arc<rooms::Store>) -> Self {
        Self {
            engine,
            events,
            rooms,
            by_device: Mutex::new(BTreeMap::new()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<Option<String>, Arc<Player>>> {
        self.by_device
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn engine(&self) -> Arc<dyn Engine> {
        Arc::clone(&self.engine)
    }

    /// The player of the output `device`. The first request opens it.
    pub(crate) fn of_device(&self, device: Option<&str>) -> Arc<Player> {
        let key = device.map(str::to_owned);
        let mut players = self.lock();
        let player = players
            .entry(key.clone())
            .or_insert_with(|| Arc::new(Player::on(self.events.clone(), key)));
        Arc::clone(player)
    }

    /// The audio output of `room`. `None` for the default output.
    pub(crate) fn device_of(&self, room: &str) -> Option<String> {
        self.rooms.get().audio(room)
    }

    pub(crate) fn of_room(&self, room: &str) -> Arc<Player> {
        self.of_device(self.device_of(room).as_deref())
    }

    pub(crate) fn of(&self, target: &Target) -> Arc<Player> {
        match (&target.device, &target.room) {
            (Some(device), _) => self.of_device(Some(device)),
            (None, Some(room)) => self.of_room(room),
            (None, None) => self.of_device(None),
        }
    }

    /// The player of the default output first, then the others.
    pub(crate) fn all(&self) -> Vec<Arc<Player>> {
        let mut all: Vec<Arc<Player>> = self.lock().values().cloned().collect();
        if all.is_empty() {
            all.push(self.of_device(None));
        }
        all
    }

    /// Stops and unloads the scene of `room` on each player.
    pub(crate) fn eject(&self, room: &str) {
        for player in self.all() {
            player.eject(room);
        }
    }

    /// A saved scene goes to each player that plays it.
    pub(crate) fn saved(&self, track: Option<&str>, id: &str, scene: &Scene) {
        for player in self.all() {
            player.saved(track, id, scene);
        }
    }

    /// [`Player::claim`] on each player. Each task ends when the streams of
    /// `ids` on that player are closed.
    pub(crate) fn claim(&self, ids: &[DeviceId], hold: Hold) -> Vec<JoinHandle<()>> {
        self.all()
            .iter()
            .filter_map(|player| player.claim(ids, hold))
            .collect()
    }

    pub(crate) fn unclaim(&self, ids: &[&DeviceId]) {
        for player in self.all() {
            player.unclaim(ids);
        }
    }

    /// The state of each player.
    pub(crate) fn states(&self) -> Value {
        let states: Vec<Value> = self.all().iter().map(|player| player.state()).collect();
        json!({ "players": states })
    }
}

/// `GET /api/audio/outputs`: the outputs of this computer, and the default.
pub(crate) async fn outputs() -> Response {
    #[cfg(feature = "audio")]
    let (outputs, default) = crate::storage::blocking(|| Ok::<_, std::io::Error>(super::outputs()))
        .await
        .unwrap_or_default();
    #[cfg(not(feature = "audio"))]
    let (outputs, default): (Vec<Value>, Option<String>) = (Vec::new(), None);
    Json(json!({ "outputs": outputs, "default": default })).into_response()
}
