//! The changes by users while a program runs, and the holds of the player.

use axum::http::StatusCode;
use govee_toolkit::DeviceId;
use serde_json::{Map, Value, json};

use super::engine::Autopilot;
use super::hands::{ALL, Hands, Player, Takeover, Taking};
use super::lane::{Lane, Level, Touch};
use super::out::Out;
use crate::inproc::{at, running};
use crate::player::FULL;
use crate::store::Refusal;

/// A show that a user loaded counts as playing for this long: the play
/// comes after the load.
const SHOW_GRACE_S: i64 = 5;

impl Autopilot {
    pub(crate) fn give_back(&self, program: Option<&str>, id: Option<&str>) -> Result<(), Refusal> {
        self.named(program)?.give_back(id)?;
        self.publish();
        Ok(())
    }

    pub(crate) fn set_level(&self, program: Option<&str>, level: u8) -> Result<(), Refusal> {
        if !(1..=FULL).contains(&level) {
            return Err(Refusal(
                StatusCode::BAD_REQUEST,
                "`level` is out of 1 to 100".to_owned(),
            ));
        }
        self.named(program)?.set_level(level)?;
        self.publish();
        Ok(())
    }
}

impl Lane {
    pub(super) async fn arbitrate(&self, out: &impl Out, second: i64) {
        let touched = std::mem::take(&mut self.lock().touched);
        if self.active().is_none() {
            return;
        }
        for touch in touched {
            match touch {
                Touch::Lights(taking) => self.lock().hands.take(taking),
                Touch::Player(client, path) => self.player_taken(out, client, &path, second).await,
            }
        }
    }

    pub(super) fn program_lights(&self) -> Vec<DeviceId> {
        let file = self.store.get();
        let running = file
            .active_in(&self.room)
            .is_some_and(|a| file.program(&a.program).is_some());
        if !running {
            return Vec::new();
        }
        self.room().iter().map(DeviceId::new).collect()
    }

    /// A load takes the player and the lights of its scene. Another request
    /// takes the player alone. The user who holds the player changes nothing.
    async fn player_taken(&self, out: &impl Out, client: Option<String>, path: &str, second: i64) {
        let holder = self.lock().hands.player().map(|t| t.client.clone());
        if holder.as_ref() == Some(&client) {
            return;
        }
        let taking = if path.ends_with("/player/load") {
            let player = out.player(&self.room).await;
            self.lock().player = Some((self.device(), running(&player)));
            let room = at(&player, "room").as_str().map(str::to_owned);
            let scene = room
                .as_deref()
                .and_then(|room| self.rooms.get().devices(room))
                .unwrap_or_default();
            let ours = self.program_lights();
            let lights = scene.into_iter().filter(|id| ours.contains(id)).collect();
            let origin = match (at(&player, "scene").as_str(), at(&player, "track").as_str()) {
                (Some(scene), _) => Some(format!("stage:{scene}")),
                (None, Some(track)) => Some(format!("track:{track}")),
                (None, None) => None,
            };
            Taking {
                client,
                origin,
                change: Map::new(),
                lights,
                parts: ALL.into_iter().collect(),
                player: Some(Player::Show),
                at: second,
            }
        } else {
            let route = path.rsplit('/').next().unwrap_or_default();
            let mut change = Map::new();
            change.insert("player".to_owned(), json!(route));
            Taking {
                client,
                origin: None,
                change,
                lights: Vec::new(),
                parts: std::collections::BTreeSet::new(),
                player: Some(Player::Hold),
                at: second,
            }
        };
        let mut run = self.lock();
        let had = run.hands.player().is_none();
        run.hands.take(taking);
        if had {
            // The show is the user's now: a stop of the program leaves it.
            run.music = false;
            run.shown = None;
        }
    }

    /// When the show of a user ends, the program gets the player and lights.
    pub(super) async fn shows(&self, out: &impl Out, second: i64) {
        let show = {
            let run = self.lock();
            run.hands
                .player()
                .filter(|takeover| takeover.player == Some(Player::Show))
                .map(|takeover| (takeover.id.clone(), takeover.since))
        };
        let Some((id, since)) = show else {
            return;
        };
        if second < since + SHOW_GRACE_S || self.playing(out).await {
            return;
        }
        let gone = self.lock().hands.release(&id);
        self.given_back(&gone.into_iter().collect::<Vec<_>>(), false);
    }

    fn device(&self) -> Option<String> {
        self.rooms.get().audio(&self.room)
    }

    /// Reads the player only when no `player` event told it for this output.
    async fn playing(&self, out: &impl Out) -> bool {
        let device = self.device();
        let known = match &self.lock().player {
            Some((of, playing)) if *of == device => Some(*playing),
            _ => None,
        };
        if let Some(playing) = known {
            return playing;
        }
        let playing = running(&out.player(&self.room).await);
        self.lock().player = Some((device, playing));
        playing
    }

    pub(super) fn player_heard(&self, device: Option<&str>, playing: bool) {
        if let Some((of, known)) = &mut self.lock().player
            && of.as_deref() == device
        {
            *known = playing;
        }
    }

    fn given_back(&self, gone: &[Takeover], stop: bool) {
        let mut run = self.lock();
        if gone.iter().any(|takeover| takeover.player.is_some()) {
            run.shown = None;
            run.reclaim |= stop;
        }
        run.dirty.extend(Hands::lights_of(gone));
    }

    /// Gives back what `id` holds, or all with no `id`. A show that the user
    /// started stops. 409 with no program that runs, 404 for an unknown `id`.
    pub(crate) fn give_back(&self, id: Option<&str>) -> Result<(), Refusal> {
        if self.active().is_none() {
            return Err(Refusal(StatusCode::CONFLICT, "no program runs".to_owned()));
        }
        let gone = {
            let mut run = self.lock();
            match id {
                Some(id) => run.hands.release(id).into_iter().collect(),
                None => run.hands.clear(),
            }
        };
        if id.is_some() && gone.is_empty() {
            return Err(Refusal(
                StatusCode::NOT_FOUND,
                "nothing holds that".to_owned(),
            ));
        }
        self.given_back(&gone, true);
        self.publish();
        self.wake.notify_one();
        Ok(())
    }

    /// Each brightness of the program, in percent. 409 with no program.
    pub(crate) fn set_level(&self, level: u8) -> Result<(), Refusal> {
        if self.active().is_none() {
            return Err(Refusal(StatusCode::CONFLICT, "no program runs".to_owned()));
        }
        let lights = self.program_lights();
        let mut run = self.lock();
        if run.level.0 != level {
            run.level = Level(level);
            run.dirty.extend(lights);
        }
        drop(run);
        self.publish();
        self.wake.notify_one();
        Ok(())
    }

    pub(super) async fn sync(&self, out: &impl Out) {
        let want = {
            let run = self.lock();
            if run.share.yielded {
                return;
            }
            let mut holds = run.hands.holds();
            for light in &run.lent {
                holds.insert(light.clone(), crate::player::Hold::Out);
            }
            (holds, run.level.0)
        };
        if self.lock().holds.as_ref() == Some(&want) {
            return;
        }
        out.holds(&self.room, Some(&want.0), want.1).await;
        self.lock().holds = Some(want);
    }

    /// The program stopped: the player claims no light any more.
    pub(super) async fn unsync(&self, out: &impl Out) {
        if self.lock().holds.take().is_some() {
            out.holds(&self.room, None, FULL).await;
        }
    }

    pub(super) fn ours(
        &self,
        changes: Vec<(String, Value)>,
        only: Option<&std::collections::BTreeSet<DeviceId>>,
    ) -> Vec<(String, Value)> {
        let run = self.lock();
        let level = run.level.0;
        changes
            .into_iter()
            .filter(|(device, _)| only.is_none_or(|only| only.contains(&DeviceId::new(device))))
            .filter_map(|(device, change)| {
                let mut change = run.hands.mine(&device, change)?;
                if let Some(value) = change.get_mut("brightness")
                    && let Some(brightness) = value.as_u64().and_then(|b| u8::try_from(b).ok())
                {
                    *value = Value::from(crate::player::scaled(brightness, level));
                }
                Some((device, change))
            })
            .collect()
    }
}
