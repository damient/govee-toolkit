//! What the engine sends, and where. [`Out`] for the server is the router in
//! process, so that the engine takes the path of `POST /api/apply` and of
//! the player, as Home does. The tests give their own.

use std::collections::HashMap;
use std::future::Future;

use serde_json::{Value, json};
use tokio::task::JoinSet;

use super::model::Scene;
use crate::inproc::{
    Api, apply_one, at, basic, basic_scene, changes, of_room, running, stage_load,
};
use crate::player::Holds;

/// The `client` of the events that the engine causes.
pub(crate) const AUTOPILOT: &str = "autopilot";

pub(crate) trait Out: Send + Sync {
    /// The basic scene `id`, as `GET /api/basic-scenes` gives it.
    fn scene(&self, id: &str) -> impl Future<Output = Option<Value>> + Send;
    /// Marks the basic scene as active and starts its track, or stops a
    /// Stage scene, on the player of `room`.
    fn music(&self, room: &str, scene: &Value) -> impl Future<Output = ()> + Send;
    /// Sends `change` to each light, over `transition_ms`. Answers the
    /// lights that did not take it.
    fn lights(
        &self,
        lights: Vec<(String, Value)>,
        transition_ms: u16,
    ) -> impl Future<Output = Vec<String>> + Send;
    /// Plays a Stage scene once, from `offset` seconds, on the player of
    /// `room`. `false` when the player refuses it.
    fn stage(&self, room: &str, scene: &Scene, offset: i64) -> impl Future<Output = bool> + Send;
    /// `GET /api/player` of the player of `room`.
    fn player(&self, room: &str) -> impl Future<Output = Value> + Send;
    /// Stops the player of `room`.
    fn stop(&self, room: &str) -> impl Future<Output = ()> + Send;
    /// The length of each Stage scene in seconds, or `None` when the
    /// library does not answer.
    fn lengths(&self) -> impl Future<Output = Option<HashMap<Scene, u32>>> + Send;
    /// The lights that users hold, for the player of `room`, and the room
    /// level. `None` when the program stops. Returns when the streams of the
    /// lights that left the show are closed.
    fn holds(
        &self,
        room: &str,
        holds: Option<&Holds>,
        level: u8,
    ) -> impl Future<Output = ()> + Send;
}

/// The changes of a basic scene for the lights of `room` alone.
pub(crate) fn room_changes(scene: &Value, room: &[String]) -> Vec<(String, Value)> {
    changes(scene)
        .into_iter()
        .filter(|(device, _)| room.iter().any(|id| id.eq_ignore_ascii_case(device)))
        .collect()
}

fn seconds(value: &Value) -> Option<u32> {
    let seconds = value.as_f64()?.ceil();
    if !(0.0..f64::from(u32::MAX)).contains(&seconds) {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the range is checked above"
    )]
    Some(seconds as u32)
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    at(value, key).as_array().map_or(&[], Vec::as_slice)
}

impl Out for Api {
    async fn holds(&self, room: &str, holds: Option<&Holds>, level: u8) {
        let body = json!({ "lights": holds, "level": level });
        self.put(&of_room("/player/holds", Some(room)), body)
            .await
            .ok();
    }

    async fn scene(&self, id: &str) -> Option<Value> {
        basic_scene(self, id).await.ok()?.map(|(scene, _)| scene)
    }

    async fn music(&self, room: &str, scene: &Value) {
        let Ok(player) = self.get(&of_room("/player", Some(room))).await else {
            return;
        };
        // A failure leaves the track as it is: the lights still change.
        basic(self, scene, &player, false, Some(room)).await.ok();
    }

    async fn lights(&self, lights: Vec<(String, Value)>, transition_ms: u16) -> Vec<String> {
        let mut set = JoinSet::new();
        for (device, change) in lights {
            let api = self.clone();
            set.spawn(async move {
                let ok = apply_one(&api, &device, change, json!(transition_ms)).await;
                (!ok).then_some(device)
            });
        }
        let mut missed = Vec::new();
        while let Some(done) = set.join_next().await {
            if let Ok(Some(device)) = done {
                missed.push(device);
            }
        }
        missed.sort();
        missed
    }

    async fn stage(&self, room: &str, scene: &Scene, offset: i64) -> bool {
        let Scene::Stage { track, scene } = scene else {
            return false;
        };
        let load = stage_load(track.as_deref(), scene);
        let at = |path: &str| of_room(path, Some(room));
        if self.post(&at("/player/load"), load).await.is_err() {
            return false;
        }
        if offset > 1 {
            self.post(&at("/player/seek"), json!({ "t": offset }))
                .await
                .ok();
        }
        self.post(&at("/player/play"), json!({})).await.is_ok()
    }

    async fn player(&self, room: &str) -> Value {
        self.get(&of_room("/player", Some(room)))
            .await
            .unwrap_or(Value::Null)
    }

    async fn stop(&self, room: &str) {
        if running(&self.player(room).await) {
            self.post(&of_room("/player/stop", Some(room)), json!({}))
                .await
                .ok();
        }
    }

    async fn lengths(&self) -> Option<HashMap<Scene, u32>> {
        let library = self.get("/library").await.ok()?;
        let mut lengths = HashMap::new();
        for track in list(&library, "tracks") {
            let (Some(id), Some(length)) =
                (at(track, "id").as_str(), seconds(at(track, "duration")))
            else {
                continue;
            };
            for scene in list(track, "scenes") {
                if let Some(scene) = at(scene, "id").as_str() {
                    let key = Scene::Stage {
                        track: Some(id.to_owned()),
                        scene: scene.to_owned(),
                    };
                    lengths.insert(key, length);
                }
            }
        }
        for scene in list(&library, "scenes") {
            if let (Some(id), Some(length)) =
                (at(scene, "id").as_str(), seconds(at(scene, "duration")))
            {
                lengths.insert(
                    Scene::Stage {
                        track: None,
                        scene: id.to_owned(),
                    },
                    length,
                );
            }
        }
        Some(lengths)
    }
}
