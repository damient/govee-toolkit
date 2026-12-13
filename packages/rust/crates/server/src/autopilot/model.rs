//! `autopilot.json`: the programs, and the program that runs in each room.

use std::collections::BTreeMap;

use axum::Json;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::store::{Checked, Entry, Listed, read_list, version};
use crate::work::is_id;

pub(crate) const VERSION: &str = "0.1.0";
const PROGRAMS: usize = 64;
/// The random scenes, the timed scenes or the schedules of one program.
const ITEMS: usize = 32;
const ID_MAX: usize = 128;
pub(crate) const DAY_S: u32 = 86_400;
/// The shortest gap between two plays of one random scene.
const GAP_MIN_S: u32 = 60;
const WEIGHT_MAX: u8 = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Autopilot {
    version: String,
    pub(crate) programs: Vec<Program>,
    /// The programs that run, one per room at most. A file of an older
    /// server holds one object here.
    #[serde(
        default,
        deserialize_with = "one_or_many",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub(crate) active: Vec<Active>,
    /// The time of a start or a stop before the rooms kept their own, in
    /// seconds since 1970.
    #[serde(default, skip_serializing_if = "crate::store::is_default")]
    pub(crate) since: i64,
    /// By room: the time of the last start or stop, in seconds since 1970.
    /// A schedule starts a program only at a time after it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) stops: BTreeMap<String, i64>,
}

fn one_or_many<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<Active>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        One(Active),
        Many(Vec<Active>),
    }
    Ok(match Option::<Either>::deserialize(from)? {
        None => Vec::new(),
        Some(Either::One(active)) => vec![active],
        Some(Either::Many(list)) => list,
    })
}

impl Default for Autopilot {
    fn default() -> Self {
        Self {
            version: VERSION.to_owned(),
            programs: Vec::new(),
            active: Vec::new(),
            since: 0,
            stops: BTreeMap::new(),
        }
    }
}

impl Autopilot {
    /// The programs, with no program that runs: the part of a backup.
    pub(crate) fn programs_only(&self) -> Self {
        Self {
            programs: self.programs.clone(),
            ..Self::default()
        }
    }

    pub(crate) fn program(&self, id: &str) -> Option<&Program> {
        self.programs.iter().find(|program| program.id == id)
    }

    /// The room of the program of `active`.
    pub(crate) fn room_of(&self, active: &Active) -> Option<&str> {
        self.program(&active.program).map(|p| p.room.as_str())
    }

    /// The program that runs in `room`.
    pub(crate) fn active_in(&self, room: &str) -> Option<&Active> {
        self.active
            .iter()
            .find(|active| self.room_of(active) == Some(room))
    }

    /// A schedule of `room` starts a program only at a time after it.
    pub(crate) fn since_of(&self, room: &str) -> i64 {
        self.stops.get(room).copied().unwrap_or(0).max(self.since)
    }

    /// The rooms of the programs, each once.
    pub(crate) fn rooms(&self) -> Vec<String> {
        let mut rooms: Vec<String> = self.programs.iter().map(|p| p.room.clone()).collect();
        rooms.sort();
        rooms.dedup();
        rooms
    }

    /// Keeps the programs that exist, and the last start in each room.
    fn tidy_active(&mut self) {
        let mut kept: Vec<Active> = Vec::new();
        let mut list = std::mem::take(&mut self.active);
        list.sort_by_key(|active| std::cmp::Reverse(active.started));
        for active in list {
            let Some(room) = self.room_of(&active) else {
                continue;
            };
            if kept.iter().all(|k| self.room_of(k) != Some(room)) {
                kept.push(active);
            }
        }
        kept.sort_by_key(|active| active.started);
        self.active = kept;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Active {
    pub(crate) program: String,
    /// In seconds since 1970. The timeline of the program counts from it.
    pub(crate) started: i64,
    /// The end of the schedule that started the program, or `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) until: Option<i64>,
    /// The seed of the random scenes.
    pub(crate) seed: u64,
    /// A start from the page: the switch, which drives the schedules, does
    /// not stop it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) manual: bool,
}

/// A scene that a program plays.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Scene {
    /// A basic scene of `basic-scenes.json`.
    Basic { scene: String },
    /// A Stage scene of the track `track`, or of no track. It plays once.
    Stage {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<String>,
        scene: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Random {
    pub(crate) scene: Scene,
    /// The gap from the end of one play to the next play, in seconds.
    pub(crate) min_s: u32,
    pub(crate) max_s: u32,
    /// A basic scene only. A Stage scene plays for its own length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) duration_s: Option<u32>,
    /// The chance against the other random scenes that can play.
    pub(crate) weight: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Timed {
    pub(crate) scene: Scene,
    /// The time from the start of the program, in seconds.
    pub(crate) at_s: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) duration_s: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Day {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Schedule {
    pub(crate) days: Vec<Day>,
    /// `HH:MM`, local time.
    pub(crate) start: String,
    /// `HH:MM`, local time. An end before the start is on the next day.
    /// `None`: the program runs until something stops it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) end: Option<String>,
}

/// A program does not check that its room or its scenes exist: the engine
/// skips what is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Program {
    #[serde(default)]
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) room: String,
    /// The basic scene that shows when no other scene plays.
    pub(crate) base: String,
    /// The transition of each change of a basic scene, in milliseconds.
    #[serde(default)]
    pub(crate) transition_ms: u16,
    #[serde(default)]
    pub(crate) random: Vec<Random>,
    #[serde(default)]
    pub(crate) timed: Vec<Timed>,
    #[serde(default)]
    pub(crate) schedules: Vec<Schedule>,
}

impl Program {
    /// Each random scene, then each timed scene, with its `duration_s`.
    pub(crate) fn scenes(&self) -> impl Iterator<Item = (&Scene, Option<u32>)> {
        let random = self.random.iter().map(|r| (&r.scene, r.duration_s));
        random.chain(self.timed.iter().map(|t| (&t.scene, t.duration_s)))
    }
}

/// Minutes from midnight of `HH:MM`.
pub(crate) fn minutes(text: &str) -> Option<u16> {
    let (hours, rest) = text.split_once(':')?;
    if hours.len() != 2 || rest.len() != 2 {
        return None;
    }
    let (hours, rest) = (hours.parse::<u16>().ok()?, rest.parse::<u16>().ok()?);
    (hours < 24 && rest < 60).then_some(hours * 60 + rest)
}

fn scene_id(text: &str) -> bool {
    !text.is_empty() && text.len() <= ID_MAX && !text.chars().any(char::is_control)
}

impl Scene {
    fn check(&self, duration: Option<u32>) -> Result<(), String> {
        match (self, duration) {
            (Self::Basic { scene }, _) if !scene_id(scene) => {
                Err(format!("`{scene}` is not a basic scene id"))
            }
            (Self::Basic { .. }, Some(1..=DAY_S)) => Ok(()),
            (Self::Basic { .. }, _) => Err(format!(
                "a basic scene takes a `duration_s` of 1 to {DAY_S}"
            )),
            (Self::Stage { .. }, Some(_)) => {
                Err("a Stage scene plays for its own length: it takes no `duration_s`".to_owned())
            }
            (Self::Stage { track, scene }, None) => {
                if !is_id(scene) || track.as_deref().is_some_and(|track| !is_id(track)) {
                    return Err("the track or the Stage scene is not a valid id".to_owned());
                }
                Ok(())
            }
        }
    }
}

impl Schedule {
    fn check(&self) -> Result<(), String> {
        let mut days = self.days.clone();
        days.sort_by_key(|day| *day as u8);
        days.dedup();
        if days.is_empty() || days.len() != self.days.len() {
            return Err("a schedule takes one day at least, and no day twice".to_owned());
        }
        let start = minutes(&self.start).ok_or("`start` takes the time as `HH:MM`")?;
        if let Some(end) = &self.end {
            let end = minutes(end).ok_or("`end` takes the time as `HH:MM`")?;
            if end == start {
                return Err("`end` is the same time as `start`".to_owned());
            }
        }
        Ok(())
    }
}

fn items(program: &Program) -> Result<(), String> {
    if program.random.len() > ITEMS || program.timed.len() > ITEMS {
        return Err(format!(
            "a program takes {ITEMS} random and {ITEMS} timed scenes at most"
        ));
    }
    if program.schedules.len() > ITEMS {
        return Err(format!("a program takes {ITEMS} schedules at most"));
    }
    for random in &program.random {
        random.scene.check(random.duration_s)?;
        if random.min_s < GAP_MIN_S || random.max_s < random.min_s || random.max_s > DAY_S {
            return Err(format!(
                "a random scene takes `min_s` of {GAP_MIN_S} at least, and a `max_s` from `min_s` to {DAY_S}"
            ));
        }
        if !(1..=WEIGHT_MAX).contains(&random.weight) {
            return Err(format!("`weight` takes 1 to {WEIGHT_MAX}"));
        }
    }
    for timed in &program.timed {
        timed.scene.check(timed.duration_s)?;
        if timed.at_s > 7 * DAY_S {
            return Err("`at_s` takes 7 days at most".to_owned());
        }
    }
    program.schedules.iter().try_for_each(Schedule::check)
}

impl Checked for Autopilot {
    fn checked(self) -> Result<Self, String> {
        version(&self.version, VERSION, "Autopilot programs")?;
        let mut file = Self {
            programs: read_list(self.programs)?,
            active: self.active,
            since: self.since,
            stops: self.stops,
            ..Self::default()
        };
        file.tidy_active();
        Ok(file)
    }
}

impl Listed for Autopilot {
    type Entry = Program;
    const AREA: &'static str = "autopilot";

    fn entries(&mut self) -> &mut Vec<Program> {
        &mut self.programs
    }

    fn answer(&self) -> Response {
        Json(json!({ "programs": self.programs, "active": self.active })).into_response()
    }

    /// A program that goes away stops. Of two programs that a change puts
    /// in one room, the last start goes on.
    fn tidy(&mut self) {
        self.tidy_active();
    }
}

impl Entry for Program {
    const PREFIX: &'static str = "program-";
    const MAX: usize = PROGRAMS;
    const NOUN: &'static str = "program";
    const ONE: &'static str = "Autopilot program";
    const PLURAL: &'static str = "Autopilot programs";

    fn id(&self) -> &str {
        &self.id
    }

    fn id_mut(&mut self) -> &mut String {
        &mut self.id
    }

    fn name_mut(&mut self) -> &mut String {
        &mut self.name
    }

    fn check(&mut self, name: &str) -> Result<(), String> {
        if !scene_id(&self.room) {
            return Err(format!("`{name}` has no room"));
        }
        if !scene_id(&self.base) {
            return Err(format!("`{name}` has no base scene"));
        }
        if self.transition_ms > crate::fade::MAX_MS {
            return Err(format!(
                "`transition_ms` is above {} ms",
                crate::fade::MAX_MS
            ));
        }
        items(self).map_err(|error| format!("`{name}`: {error}"))
    }
}
