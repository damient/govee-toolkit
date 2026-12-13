use std::time::Duration;

use crate::codec::Mode;
use crate::device::DeviceHandle;
use crate::devices::{Devices, Outcome};
use crate::error::Error;
use crate::transport::DeviceId;
use crate::verbs::{Music, MusicControls, Painting};

/// One role verb, for [`Devices::apply`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verb {
    /// [`crate::DeviceHandle::power`].
    Power(bool),
    /// [`crate::DeviceHandle::brightness`].
    Brightness(i64),
    /// [`crate::DeviceHandle::color`].
    Color([u8; 3]),
    /// [`crate::DeviceHandle::color_temp`], in kelvin.
    ColorTemp(i64),
    /// [`crate::DeviceHandle::segment`].
    Segment(Painting),
    /// [`crate::DeviceHandle::gradient`].
    Gradient(bool),
    /// [`crate::DeviceHandle::music`].
    Music(Music),
    /// [`crate::DeviceHandle::music_with`].
    MusicWith(Music, MusicControls),
    /// [`crate::DeviceHandle::scene_named`], with the name or the code.
    Scene(String),
    /// [`crate::DeviceHandle::scene_hue`], with the name or the code, and the
    /// turn in degrees.
    SceneHue(String, u16),
}

impl Verb {
    /// The name that a step reports, in snake case.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Power(_) => "power",
            Self::Brightness(_) => "brightness",
            Self::Color(_) => "color",
            Self::ColorTemp(_) => "color_temp",
            Self::Segment(_) => "segment",
            Self::Gradient(_) => "gradient",
            Self::Music(_) | Self::MusicWith(..) => "music",
            Self::Scene(_) | Self::SceneHue(..) => "scene",
        }
    }

    /// `true` for a verb that repaints every LED, which replaces a drawing.
    #[must_use]
    pub fn repaints(&self) -> bool {
        match self {
            Self::Color(_)
            | Self::ColorTemp(_)
            | Self::Segment(_)
            | Self::Music(_)
            | Self::MusicWith(..)
            | Self::Scene(_)
            | Self::SceneHue(..) => true,
            Self::Power(_) | Self::Brightness(_) | Self::Gradient(_) => false,
        }
    }

    /// Power on goes first, so that the later verbs reach a lit device.
    fn rank(&self) -> u8 {
        match self {
            Self::Power(true) => 0,
            Self::Gradient(_) => 1,
            Self::Brightness(_) => 2,
            Self::ColorTemp(_) => 3,
            Self::Color(_) => 4,
            Self::Segment(_) => 5,
            Self::Music(_) | Self::MusicWith(..) => 6,
            Self::Scene(_) | Self::SceneHue(..) => 7,
            Self::Power(false) => 8,
        }
    }
}

/// What one verb of [`Devices::apply`] answered.
#[derive(Debug)]
pub struct AppliedStep {
    /// [`Verb::name`].
    pub name: &'static str,
    /// One per member that the step reached, in member order.
    pub outcomes: Vec<Outcome>,
}

/// What [`Devices::apply`] answered.
#[derive(Debug)]
pub struct Applied {
    /// [`Devices::ensure_known`], run before the verbs.
    pub reached: Vec<Outcome<Mode>>,
    /// One per verb, in the order sent.
    pub steps: Vec<AppliedStep>,
}

impl Applied {
    /// Every failure: the scan first, then each step.
    pub fn failures(&self) -> impl Iterator<Item = (&DeviceId, &Error)> {
        let reached = self.reached.iter().filter_map(failed);
        let steps = self
            .steps
            .iter()
            .flat_map(|step| step.outcomes.iter().filter_map(failed));
        reached.chain(steps)
    }

    /// The line that reports the failures, `None` when clean. A set of one
    /// member reports the error's own message.
    #[must_use]
    pub fn verdict(&self) -> Option<String> {
        let mut failures = self.failures();
        let (first_id, first) = failures.next()?;
        let members = self.reached.len();
        if members == 1 {
            return Some(first.to_string());
        }
        let mut ids = vec![first_id];
        for (id, _) in failures {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        Some(format!(
            "{} of {members} devices failed: {}",
            ids.len(),
            ids.join(", ")
        ))
    }

    /// Whether every member took every step.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.failures().next().is_none()
    }
}

fn failed<T>(outcome: &Outcome<T>) -> Option<(&DeviceId, &Error)> {
    outcome
        .result
        .as_ref()
        .err()
        .map(|error| (&outcome.id, error))
}

impl Devices<'_> {
    /// Send one verb to every member.
    pub async fn play(&self, verb: &Verb) -> Vec<Outcome> {
        match verb {
            Verb::Power(on) => self.power(*on).await,
            Verb::Brightness(level) => self.brightness(*level).await,
            Verb::Color(rgb) => self.color(*rgb).await,
            Verb::ColorTemp(kelvin) => self.color_temp(*kelvin).await,
            Verb::Segment(painting) => self.segment(&painting.paint()).await,
            Verb::Gradient(on) => self.gradient(*on).await,
            Verb::Music(music) => self.music(music).await,
            Verb::MusicWith(music, controls) => self.music_with(music, controls).await,
            Verb::Scene(query) => self.scene(query).await,
            Verb::SceneHue(query, hue) => self.scene_hue(query, *hue).await,
        }
    }

    /// Scan for the members, then send the verbs, power on first and power off
    /// last. A member that fails takes no later step. Two steps are
    /// [`DeviceHandle::command_gap`] apart, the longest gap of the members.
    /// The members that a transport already heard from go at once: a member
    /// that waits for a scan holds back no other member.
    pub async fn apply(&self, mut verbs: Vec<Verb>) -> Applied {
        verbs.sort_by_key(Verb::rank);
        let (known, unknown): (Vec<_>, Vec<_>) = self
            .members()
            .iter()
            .cloned()
            .partition(DeviceHandle::is_heard);
        if known.is_empty() || unknown.is_empty() {
            return self.steps(&verbs).await;
        }
        let (fast, slow) = futures_util::future::join(
            Devices::new(known).steps(&verbs),
            Devices::new(unknown).steps(&verbs),
        )
        .await;
        merge(self.members(), fast, slow)
    }

    async fn steps(&self, verbs: &[Verb]) -> Applied {
        let reached = self.ensure_known().await;
        let mut live = passed(self.members(), &reached);
        let mut steps = Vec::with_capacity(verbs.len());
        for verb in verbs {
            if live.is_empty() {
                break;
            }
            if !steps.is_empty() {
                // A device can drop a command that arrives directly behind two
                // others.
                tokio::time::sleep(longest_gap(&live)).await;
            }
            let outcomes = Devices::new(live.clone()).play(verb).await;
            live = passed(&live, &outcomes);
            steps.push(AppliedStep {
                name: verb.name(),
                outcomes,
            });
        }
        Applied { reached, steps }
    }
}

/// `reached` in the order of `members`. Step `n` of each part sends the same
/// verb, so the outcomes of the two parts join step by step.
fn merge(members: &[DeviceHandle<'_>], fast: Applied, slow: Applied) -> Applied {
    let mut parts: Vec<Outcome<Mode>> = fast.reached.into_iter().chain(slow.reached).collect();
    let reached = members
        .iter()
        .filter_map(|member| {
            let at = parts
                .iter()
                .position(|outcome| &outcome.id == member.id())?;
            Some(parts.swap_remove(at))
        })
        .collect();
    let mut steps = fast.steps;
    for (at, step) in slow.steps.into_iter().enumerate() {
        match steps.get_mut(at) {
            Some(joined) => joined.outcomes.extend(step.outcomes),
            None => steps.push(step),
        }
    }
    Applied { reached, steps }
}

/// A member whose mode is unknown adds no wait: its send fails on its own.
fn longest_gap(members: &[DeviceHandle<'_>]) -> Duration {
    members
        .iter()
        .filter_map(|member| member.command_gap().ok())
        .max()
        .unwrap_or(Duration::ZERO)
}

/// Each outcome answers the member at its place.
fn passed<'a, T>(members: &[DeviceHandle<'a>], outcomes: &[Outcome<T>]) -> Vec<DeviceHandle<'a>> {
    members
        .iter()
        .zip(outcomes)
        .filter(|(_, outcome)| outcome.result.is_ok())
        .map(|(handle, _)| handle.clone())
        .collect()
}
