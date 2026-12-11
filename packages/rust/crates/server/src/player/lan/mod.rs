//! The lights over `lan`: a stream per light with segments, a color per bulb.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::join_all;
use govee_toolkit::stream::SegmentStream;
use govee_toolkit::{DeviceId, DeviceStatus, Govee, Verb};
use tokio::time::Instant;

use super::deliver::{fault, lock, send};
use super::engine::{FULL, Fault, Hold, Holds, scaled};
use super::lights::{Entry, LightPlan, Lights, Pacer, resample};
use super::outro::{self, Outro};
use super::start::Before;
use crate::devices::Sdk;
use crate::fade;
use crate::fade::plan::level;
use crate::stage::Output;

mod hold;
mod open;

use open::{Opening, open_one};

const HOLD: Duration = Duration::from_millis(200);

const BLACK: [u8; 3] = [0, 0, 0];

#[derive(Debug, Clone)]
struct Saved {
    device: DeviceId,
    verbs: Vec<Verb>,
    status: DeviceStatus,
}

/// Where a light starts the scene from.
#[derive(Debug, Clone, Default)]
enum Intro {
    /// The status of the light is not read yet. A bulb waits for it.
    #[default]
    Unread,
    Look(Before),
    Scene,
}

#[derive(Debug, Default)]
struct Shared {
    govee: Mutex<Option<Arc<Govee>>>,
    /// One per plan, `Some` while the stream is open.
    streams: Mutex<Vec<Option<Arc<SegmentStream>>>>,
    saved: Mutex<Vec<Saved>>,
    faults: Arc<Mutex<Vec<Fault>>>,
    /// One per plan.
    intros: Mutex<Vec<Intro>>,
    /// One per plan: the look before the scene, for the end.
    looks: Mutex<Vec<Option<Before>>>,
    /// The lights that left the scene: an opening in flight drops them.
    out: Mutex<std::collections::BTreeSet<DeviceId>>,
}

#[derive(Debug)]
pub(crate) struct Lan {
    sdk: Arc<Sdk>,
    plans: Vec<LightPlan>,
    shared: Arc<Shared>,
    pacers: Vec<Pacer>,
    /// A bulb follows the beats until this time.
    last_beat: Option<f64>,
    entry: Entry,
    /// One per plan: the brightness waits for the first frame. Sent before
    /// it, the brightness lights the previous look of the light for an
    /// instant.
    dim: Vec<bool>,
    /// One per plan: the time of the first frame.
    since: Vec<Option<Instant>>,
    /// One per plan: the colors that the light received last.
    last: Vec<Vec<[u8; 3]>>,
    held: Holds,
    /// The room level, in percent of the brightness of each plan.
    level: u8,
}

impl Lan {
    pub(crate) fn new(
        sdk: Arc<Sdk>,
        plans: Vec<LightPlan>,
        last_beat: Option<f64>,
        entry: Entry,
    ) -> Self {
        let intro = if entry.blackout || entry.transition.is_zero() {
            Intro::Scene
        } else {
            Intro::Unread
        };
        Self {
            pacers: vec![Pacer::default(); plans.len()],
            dim: vec![!entry.blackout; plans.len()],
            since: vec![None; plans.len()],
            last: vec![Vec::new(); plans.len()],
            shared: Arc::new(Shared {
                streams: Mutex::new(vec![None; plans.len()]),
                intros: Mutex::new(vec![intro; plans.len()]),
                looks: Mutex::new(vec![None; plans.len()]),
                ..Shared::default()
            }),
            sdk,
            plans,
            last_beat,
            entry,
            held: Holds::new(),
            level: FULL,
        }
    }

    fn held(&self, plan: &LightPlan) -> Option<Hold> {
        self.held.get(&plan.device).copied()
    }

    fn brightness(&self, plan: &LightPlan) -> i64 {
        i64::from(scaled(plan.brightness, self.level))
    }

    /// Takes the stream and the saved state of each light that goes back to
    /// its look before the scene over the transition.
    fn outros(
        &self,
        streams: &mut [Option<Arc<SegmentStream>>],
        saved: &mut Vec<Saved>,
    ) -> Vec<(DeviceStatus, Outro)> {
        let looks = std::mem::take(&mut *lock(&self.shared.looks));
        if self.entry.blackout || self.entry.transition.is_zero() {
            return Vec::new();
        }
        let mut outros = Vec::new();
        for (index, plan) in self.plans.iter().enumerate() {
            let before = looks.get(index).cloned().flatten();
            let last = self.last.get(index).filter(|last| !last.is_empty());
            let (Some(before), Some(last)) = (before, last) else {
                continue;
            };
            let stream = streams.get_mut(index).and_then(Option::take);
            if plan.stream && stream.is_none() {
                continue;
            }
            let Some(at) = saved.iter().position(|light| light.device == plan.device) else {
                continue;
            };
            let light = saved.remove(at);
            let outro = Outro {
                device: light.device,
                stream,
                before,
                last: last.clone(),
                verbs: light.verbs,
                time: self.entry.transition,
            };
            outros.push((light.status, outro));
        }
        outros
    }

    /// The colors to send to the light at `index`: the scene, or the look
    /// before it mixed into the scene. `None`: wait. During the mix, also
    /// the share of the scene and the brightness before it.
    fn colors(&mut self, index: usize, scene: Vec<[u8; 3]>) -> Option<(Vec<[u8; 3]>, Option<Mix>)> {
        let mut intros = lock(&self.shared.intros);
        let intro = intros.get_mut(index)?;
        let before = match intro {
            Intro::Unread => return None,
            Intro::Scene => return Some((scene, None)),
            Intro::Look(before) => before,
        };
        let since = *self.since.get_mut(index)?.get_or_insert_with(Instant::now);
        let f = since.elapsed().as_secs_f64() / self.entry.transition.as_secs_f64();
        if f >= 1.0 {
            *intro = Intro::Scene;
            return Some((scene, None));
        }
        // The brightness ramps beside the colors, so the colors stay as they
        // are: a scale by the brightness flashes when the two do not land
        // together.
        let mix = Mix {
            f,
            from: before.brightness(),
            left: self.entry.transition.saturating_sub(since.elapsed()),
        };
        Some((before.mix(&scene, f, false), Some(mix)))
    }
}

/// A light during its mix into the scene.
#[derive(Debug, Clone, Copy)]
struct Mix {
    /// The share of the scene, 0 to 1.
    f: f64,
    /// The brightness before the scene.
    from: Option<i64>,
    /// The time to the end of the mix.
    left: Duration,
}

/// `true` once, for a flag that is set.
fn take(flags: &mut [bool], index: usize) -> bool {
    flags.get_mut(index).is_some_and(std::mem::take)
}

fn spawn_send(shared: &Arc<Shared>, device: &DeviceId, verbs: Vec<Verb>) {
    let Some(govee) = lock(&shared.govee).clone() else {
        return;
    };
    let (shared, device) = (Arc::clone(shared), device.clone());
    tokio::spawn(async move {
        send(&govee, &device, &shared.faults, verbs, None).await;
    });
}

impl Lights for Lan {
    fn open(&mut self) {
        for plan in &self.plans {
            self.sdk.fades().stop(&plan.device);
        }
        let count = self.plans.len();
        self.dim = self
            .plans
            .iter()
            .map(|plan| !self.entry.blackout && self.held(plan).is_none())
            .collect();
        self.since = vec![None; count];
        self.last = vec![Vec::new(); count];
        let (sdk, shared, plans, entry) = (
            Arc::clone(&self.sdk),
            Arc::clone(&self.shared),
            self.plans.clone(),
            self.entry.clone(),
        );
        tokio::spawn(async move {
            let govee = match sdk.get().await {
                Ok(govee) => govee,
                Err(error) => {
                    for plan in &plans {
                        fault(&shared.faults, &plan.device, &error);
                    }
                    return;
                }
            };
            *lock(&shared.govee) = Some(Arc::clone(&govee));
            let fades = !entry.blackout && !entry.transition.is_zero();
            let out = lock(&shared.out).clone();
            let plans = plans.into_iter().enumerate();
            let each =
                plans
                    .filter(|(_, plan)| !out.contains(&plan.device))
                    .map(|(index, plan)| {
                        let opening = Opening {
                            blackout: entry.blackout,
                            fades,
                            look: sdk.shown().get(&plan.device),
                            library: entry.scenes.get(plan.device.as_str()).cloned(),
                        };
                        open_one(
                            Arc::clone(&shared),
                            Arc::clone(&govee),
                            index,
                            plan,
                            opening,
                        )
                    });
            join_all(each).await;
        });
    }

    fn frame(&mut self, t: f64, output: &Output, beat: Option<u32>) {
        let last_beat = self.last_beat;
        let shared = Arc::clone(&self.shared);
        let mut streams = lock(&shared.streams);
        let plans = self.plans.clone();
        for (index, plan) in plans.iter().enumerate() {
            let rgb = || output.light_at(index).unwrap_or_default();
            if plan.stream {
                let Some(slot) = streams.get_mut(index) else {
                    continue;
                };
                let Some(stream) = slot.as_ref() else {
                    continue;
                };
                let painted = self.since.get(index).is_some_and(Option::is_some);
                let scene = resample(rgb(), plan.zones);
                let Some((colors, mix)) = self.colors(index, scene) else {
                    continue;
                };
                if let Some(since) = self.since.get_mut(index) {
                    since.get_or_insert_with(Instant::now);
                }
                let sent = stream.set_all(&colors);
                if let Some(last) = self.last.get_mut(index) {
                    *last = colors;
                }
                let failed = sent
                    .err()
                    .map(|e| e.to_string())
                    .or_else(|| stream.error().map(|e| e.to_string()));
                if let Some(error) = failed {
                    fault(&self.shared.faults, &plan.device, &error);
                    if let Some(stream) = slot.take() {
                        tokio::spawn(async move { stream.close().await });
                    }
                    continue;
                }
                // The brightness goes one frame after the first frame: the
                // channel shows the frame by then.
                if painted && take(&mut self.dim, index) {
                    let to = self.brightness(plan);
                    match mix.and_then(|mix| mix.from.map(|from| (from, mix.left))) {
                        Some((from, left)) => {
                            fade::ramp_level(&self.sdk, &plan.device, (from, to), left);
                        }
                        None => spawn_send(&self.shared, &plan.device, vec![Verb::Brightness(to)]),
                    }
                }
                continue;
            }
            if self.held(plan) == Some(Hold::Out) {
                continue;
            }
            let due = self
                .pacers
                .get_mut(index)
                .is_some_and(|pacer| pacer.due(t, beat, last_beat));
            if !due {
                continue;
            }
            // A bulb takes its brightness with its colors.
            let Some((colors, mix)) = self.colors(index, resample(rgb(), 1)) else {
                continue;
            };
            if let Some(color) = colors.first() {
                let mut verbs = vec![Verb::Color(*color)];
                let to = self.brightness(plan);
                let free = self.held(plan).is_none();
                match mix.and_then(|mix| mix.from.map(|from| (from, mix.f))) {
                    Some((from, f)) if free => verbs.push(Verb::Brightness(level(from, to, f))),
                    None if take(&mut self.dim, index) => verbs.push(Verb::Brightness(to)),
                    _ => {}
                }
                spawn_send(&self.shared, &plan.device, verbs);
            }
            if let Some(last) = self.last.get_mut(index) {
                *last = colors;
            }
        }
    }

    fn stop(&mut self) {
        let shared = Arc::clone(&self.shared);
        let mut streams: Vec<Option<Arc<SegmentStream>>> =
            lock(&shared.streams).iter_mut().map(Option::take).collect();
        let mut saved = std::mem::take(&mut *lock(&shared.saved));
        hold::keep_held(&mut saved, &self.held);
        let govee = lock(&shared.govee).clone();
        let blackout = self.entry.blackout;
        if let Some(govee) = &govee {
            for (status, outro) in self.outros(&mut streams, &mut saved) {
                let task = outro::play(Arc::clone(govee), outro, Arc::clone(&shared.faults));
                fade::run(&self.sdk, &status.id, &status, task);
            }
        }
        let streams: Vec<Arc<SegmentStream>> = streams.into_iter().flatten().collect();
        tokio::spawn(async move {
            if blackout {
                for stream in &streams {
                    let _ = stream.fill(BLACK);
                }
                tokio::time::sleep(HOLD).await;
            }
            join_all(streams.iter().map(|stream| stream.close())).await;
            if let Some(govee) = govee {
                let (shared, govee) = (&shared, &govee);
                let each = saved.into_iter().map(|light| async move {
                    send(govee, &light.device, &shared.faults, light.verbs, None).await;
                });
                join_all(each).await;
            }
        });
    }

    fn faults(&mut self) -> Vec<Fault> {
        std::mem::take(&mut *lock(&self.shared.faults))
    }

    fn hold(&mut self, holds: &Holds, level: u8) -> Vec<tokio::task::JoinHandle<()>> {
        self.apply_holds(holds, level)
    }
}
