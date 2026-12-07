//! The cues of a `cues` scene: `docs/stage.md`, "Cue".

use serde::{Deserialize, Serialize};

use crate::change::Set;

mod check;
mod paint;
#[cfg(test)]
mod tests;

pub(crate) use check::check;
pub(crate) use paint::paint;

/// One cue: some values on some lights at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    /// Unique in the scene.
    pub id: String,
    /// The row id.
    #[serde(default)]
    pub row: String,
    /// Seconds.
    pub at: f64,
    /// The device ids that the cue sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<Vec<String>>,
    /// The name that the timeline shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub(crate) set: Set,
}

impl Cue {
    /// `true` when the cue sets `light`.
    #[must_use]
    pub fn sets(&self, light: &str) -> bool {
        self.only
            .as_ref()
            .is_none_or(|only| only.iter().any(|id| id == light))
    }
}

/// `None` keeps the value of the light before `play`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LightState {
    pub(crate) power: Option<bool>,
    pub(crate) brightness: Option<i64>,
    /// The look keys of a [`Set`], and nothing else.
    pub(crate) look: Option<Set>,
    pub(crate) gradient: Option<bool>,
}

impl LightState {
    fn take(&mut self, set: &Set) {
        if set.power.is_some() {
            self.power = set.power;
        }
        if set.brightness.is_some() {
            self.brightness = set.brightness;
        }
        if set.looks() > 0 {
            self.look = Some(set.look());
        }
        if set.gradient.is_some() {
            self.gradient = set.gradient;
        }
    }

    /// Empty when no cue set the light yet.
    pub(crate) fn set(&self) -> Set {
        let mut set = self.look.clone().unwrap_or_default();
        set.power = self.power;
        set.brightness = self.brightness;
        set.gradient = self.gradient;
        set
    }
}

/// By `at`, then by the place in the list. Build it once per scene.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Cues(Vec<Cue>);

impl Cues {
    pub(crate) fn new(cues: &[Cue]) -> Self {
        let mut sorted = cues.to_vec();
        sorted.sort_by(|a, b| a.at.total_cmp(&b.at));
        Self(sorted)
    }

    #[must_use]
    pub(crate) fn state_at(&self, light: &str, t: f64) -> LightState {
        let end = self.0.partition_point(|c| c.at <= t);
        let mut state = LightState::default();
        for cue in self.0.iter().take(end).filter(|c| c.sets(light)) {
            state.take(&cue.set);
        }
        state
    }

    /// Each cue whose `at - lead` is in `(from, to]`.
    pub(crate) fn due<'a>(
        &'a self,
        light: &'a str,
        lead: f64,
        from: f64,
        to: f64,
    ) -> impl Iterator<Item = &'a Cue> {
        let start = self.0.partition_point(|c| c.at - lead <= from);
        let end = self.0.partition_point(|c| c.at - lead <= to);
        self.0
            .get(start..end)
            .unwrap_or_default()
            .iter()
            .filter(move |c| c.sets(light))
    }
}
