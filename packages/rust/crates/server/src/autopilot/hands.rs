//! What users hold in the room of the program. Each part of a light
//! belongs to the program, or to the last change by a user that set it.
//! A release gives the parts back to the program, not to an older change.

use std::collections::{BTreeMap, BTreeSet};

use govee_toolkit::DeviceId;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::player::{Hold, Holds};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Part {
    Power,
    Brightness,
    /// The color, the white, a scene of the device, a drawing or a music
    /// effect.
    Look,
}

pub(crate) const ALL: [Part; 3] = [Part::Power, Part::Brightness, Part::Look];

impl Part {
    /// What a user who holds `parts` of a light takes from the show: the
    /// power or the look take the whole light, the brightness alone its level.
    pub(crate) fn hold(parts: &BTreeSet<Self>) -> Option<Hold> {
        if parts.contains(&Self::Power) || parts.contains(&Self::Look) {
            Some(Hold::Out)
        } else {
            parts.contains(&Self::Brightness).then_some(Hold::Level)
        }
    }
}

/// How a change by a user holds the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Player {
    /// A show that the user started. It ends with the show.
    Show,
    /// A stop, a pause or a seek of the show of the program. It ends with
    /// a release.
    Hold,
}

/// One change by a user, and what it still holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Takeover {
    pub(crate) id: String,
    /// `remote`, or the `X-Studio-Client` of the change.
    pub(crate) client: Option<String>,
    /// `basic:<id>`, `remote:<id>` or `stage:<scene>`.
    pub(crate) origin: Option<String>,
    /// The values of the last change: `power`, `brightness`, `color`,
    /// `color_temp`, and `look`, the kind of look.
    pub(crate) change: Map<String, Value>,
    pub(crate) lights: BTreeMap<DeviceId, BTreeSet<Part>>,
    pub(crate) player: Option<Player>,
    /// Seconds since 1970.
    pub(crate) since: i64,
}

impl Takeover {
    fn empty(&self) -> bool {
        self.lights.is_empty() && self.player.is_none()
    }
}

/// A change by a user, before it goes in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Taking {
    pub(crate) client: Option<String>,
    pub(crate) origin: Option<String>,
    pub(crate) change: Map<String, Value>,
    pub(crate) lights: Vec<DeviceId>,
    pub(crate) parts: BTreeSet<Part>,
    pub(crate) player: Option<Player>,
    pub(crate) at: i64,
}

impl Taking {
    /// The parts and the values of an `applied` event.
    pub(crate) fn of_event(event: &Value, lights: Vec<DeviceId>, at: i64) -> Self {
        let field = |key: &str| event.get(key).filter(|value| !value.is_null());
        let mut parts = BTreeSet::new();
        let mut change = Map::new();
        for (key, part) in [("power", Part::Power), ("brightness", Part::Brightness)] {
            if let Some(value) = field(key) {
                parts.insert(part);
                change.insert(key.to_owned(), value.clone());
            }
        }
        let looks = [
            "color",
            "color_temp",
            "segment",
            "scene",
            "drawing",
            "music",
        ];
        if let Some(kind) = looks.into_iter().find(|key| field(key).is_some()) {
            parts.insert(Part::Look);
            change.insert("look".to_owned(), Value::from(kind));
            for key in ["color", "color_temp"] {
                if let Some(value) = field(key) {
                    change.insert(key.to_owned(), value.clone());
                }
            }
        }
        Self {
            client: event
                .get("client")
                .and_then(Value::as_str)
                .map(str::to_owned),
            origin: event
                .get("origin")
                .and_then(Value::as_str)
                .map(str::to_owned),
            change,
            lights,
            parts,
            player: None,
            at,
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Hands {
    /// The oldest first.
    list: Vec<Takeover>,
    next: u64,
}

impl Hands {
    pub(crate) fn list(&self) -> &[Takeover] {
        &self.list
    }

    /// The change that `taking` repeats: the same source and origin. With
    /// no origin, also the same lights and parts, as the steps of a slider.
    fn repeated(&self, taking: &Taking) -> Option<usize> {
        let at = self.list.len().checked_sub(1)?;
        let last = self.list.get(at)?;
        let same = last.client == taking.client && last.origin == taking.origin;
        if !same {
            return None;
        }
        if taking.origin.is_some() {
            return Some(at);
        }
        let lights: BTreeSet<&DeviceId> = taking.lights.iter().collect();
        let fits = last.lights.keys().collect::<BTreeSet<_>>() == lights
            && last.lights.values().all(|parts| *parts == taking.parts)
            && last.player == taking.player;
        fits.then_some(at)
    }

    pub(crate) fn take(&mut self, taking: Taking) {
        if taking.lights.is_empty() && taking.player.is_none() {
            return;
        }
        let mut takeover = if let Some(at) = self.repeated(&taking) {
            self.list.remove(at)
        } else {
            self.next += 1;
            Takeover {
                id: self.next.to_string(),
                client: taking.client.clone(),
                origin: taking.origin.clone(),
                change: Map::new(),
                lights: BTreeMap::new(),
                player: None,
                since: taking.at,
            }
        };
        for other in &mut self.list {
            for light in &taking.lights {
                if let Some(parts) = other.lights.get_mut(light) {
                    parts.retain(|part| !taking.parts.contains(part));
                }
            }
            other.lights.retain(|_, parts| !parts.is_empty());
            if taking.player.is_some() {
                other.player = None;
            }
        }
        self.list.retain(|other| !other.empty());
        for light in taking.lights {
            let parts = takeover.lights.entry(light).or_default();
            parts.extend(taking.parts.iter().copied());
        }
        takeover.change.extend(taking.change);
        takeover.player = taking.player.or(takeover.player);
        takeover.since = taking.at;
        self.list.push(takeover);
    }

    /// The takeover that went away, or `None` for an unknown `id`.
    pub(crate) fn release(&mut self, id: &str) -> Option<Takeover> {
        let at = self.list.iter().position(|takeover| takeover.id == id)?;
        Some(self.list.remove(at))
    }

    pub(crate) fn clear(&mut self) -> Vec<Takeover> {
        std::mem::take(&mut self.list)
    }

    /// The takeover that holds the player. `None`: the program holds it.
    pub(crate) fn player(&self) -> Option<&Takeover> {
        self.list.iter().find(|takeover| takeover.player.is_some())
    }

    fn owner(&self, light: &DeviceId, part: Part) -> Option<&Takeover> {
        self.list.iter().find(|takeover| {
            takeover
                .lights
                .get(light)
                .is_some_and(|parts| parts.contains(&part))
        })
    }

    /// The lights of the show of the player that users hold apart from the
    /// show: a light whose power or look a user holds leaves the show.
    pub(crate) fn holds(&self) -> Holds {
        let holder = self.player().map(|takeover| takeover.id.as_str());
        let mut holds = Holds::new();
        for takeover in &self.list {
            if Some(takeover.id.as_str()) == holder {
                continue;
            }
            for (light, parts) in &takeover.lights {
                let hold = Part::hold(parts).unwrap_or(Hold::Level);
                let slot = holds.entry(light.clone()).or_insert(hold);
                if hold == Hold::Out {
                    *slot = Hold::Out;
                }
            }
        }
        holds
    }

    /// The change of the program for `light`, less what users hold. `None`
    /// when nothing is left, or when a user switched the light off.
    pub(crate) fn mine(&self, light: &str, mut change: Value) -> Option<Value> {
        let light = DeviceId::new(light);
        let fields = change.as_object_mut()?;
        if let Some(owner) = self.owner(&light, Part::Power) {
            if owner.change.get("power") == Some(&Value::Bool(false)) {
                return None;
            }
            fields.remove("power");
        }
        if self.owner(&light, Part::Brightness).is_some() {
            fields.remove("brightness");
        }
        if self.owner(&light, Part::Look).is_some() {
            for key in ["color", "color_temp", "draw"] {
                fields.remove(key);
            }
        }
        (!fields.is_empty()).then_some(change)
    }

    /// The lights that a release gives back to the program.
    pub(crate) fn lights_of(takeovers: &[Takeover]) -> BTreeSet<DeviceId> {
        takeovers
            .iter()
            .flat_map(|takeover| takeover.lights.keys().cloned())
            .collect()
    }
}
