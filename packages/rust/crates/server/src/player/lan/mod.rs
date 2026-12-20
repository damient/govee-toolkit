//! The lights over `lan`: a stream per light with segments, a color per bulb.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::join_all;
use govee_toolkit::stream::SegmentStream;
use govee_toolkit::{DeviceId, DeviceStatus, Govee, Verb};

use super::deliver::{fault, lock, send};
use super::engine::{FULL, Fault, Hold, Holds, scaled};
use super::lights::{Entry, LightPlan, Lights, changed, resample};
use super::outro::{self, Outro};
use super::start::Before;
use crate::devices::Sdk;
use crate::fade;
use crate::fade::plan::level as level_at;
use crate::stage::Output;

mod hold;
mod open;
mod slot;

use open::{Opening, open_one};
use slot::{Intro, Light, Slot, colors};

/// The brightness command needs this time to land before the close.
pub(super) const HOLD: Duration = Duration::from_millis(200);

const BLACK: [u8; 3] = [0, 0, 0];

#[derive(Debug, Clone)]
struct Saved {
    device: DeviceId,
    verbs: Vec<Verb>,
    status: DeviceStatus,
}

#[derive(Debug, Default)]
struct Shared {
    govee: Mutex<Option<Arc<Govee>>>,
    slots: Mutex<Vec<Slot>>,
    saved: Mutex<Vec<Saved>>,
    faults: Arc<Mutex<Vec<Fault>>>,
    /// The lights that left the scene: an opening in flight drops them.
    out: Mutex<std::collections::BTreeSet<DeviceId>>,
}

#[derive(Debug)]
pub(crate) struct Lan {
    sdk: Arc<Sdk>,
    plans: Arc<[LightPlan]>,
    shared: Arc<Shared>,
    lights: Vec<Light>,
    /// A bulb follows the beats until this time.
    last_beat: Option<f64>,
    entry: Entry,
    held: Holds,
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
        let slots = plans
            .iter()
            .map(|_| Slot {
                intro: intro.clone(),
                ..Slot::default()
            })
            .collect();
        let lights = plans
            .iter()
            .map(|_| Light {
                dim: !entry.blackout,
                ..Light::default()
            })
            .collect();
        Self {
            lights,
            shared: Arc::new(Shared {
                slots: Mutex::new(slots),
                ..Shared::default()
            }),
            sdk,
            plans: plans.into(),
            last_beat,
            entry,
            held: Holds::new(),
            level: FULL,
        }
    }

    fn held(&self, plan: &LightPlan) -> Option<Hold> {
        self.held.get(&plan.device).copied()
    }

    fn outros(
        &self,
        taken: &mut [(Option<Arc<SegmentStream>>, Option<Before>)],
        saved: &mut Vec<Saved>,
    ) -> Vec<(DeviceStatus, Outro)> {
        if self.entry.blackout || self.entry.transition.is_zero() {
            return Vec::new();
        }
        let mut outros = Vec::new();
        let each = self.plans.iter().zip(&self.lights).zip(taken.iter_mut());
        for ((plan, light), (stream, look)) in each {
            let last = Some(&light.last).filter(|last| !last.is_empty());
            let (Some(before), Some(last)) = (look.take(), last) else {
                continue;
            };
            let stream = stream.take();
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
        for plan in self.plans.iter() {
            self.sdk.fades().stop(&plan.device);
        }
        for (plan, light) in self.plans.iter().zip(&mut self.lights) {
            light.reset(!self.entry.blackout && !self.held.contains_key(&plan.device));
        }
        let (sdk, shared, plans, entry) = (
            Arc::clone(&self.sdk),
            Arc::clone(&self.shared),
            Arc::clone(&self.plans),
            self.entry.clone(),
        );
        tokio::spawn(async move {
            let govee = match sdk.get().await {
                Ok(govee) => govee,
                Err(error) => {
                    for plan in plans.iter() {
                        fault(&shared.faults, &plan.device, &error);
                    }
                    return;
                }
            };
            *lock(&shared.govee) = Some(Arc::clone(&govee));
            let fades = !entry.blackout && !entry.transition.is_zero();
            let out = lock(&shared.out).clone();
            let plans = plans.iter().enumerate();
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
                            plan.clone(),
                            opening,
                        )
                    });
            join_all(each).await;
        });
    }

    fn frame(&mut self, t: f64, now: &Output, ahead: &Output, beat: Option<u32>) {
        let Self {
            sdk,
            plans,
            shared,
            lights,
            last_beat,
            entry,
            held,
            level,
        } = self;
        let mut slots = lock(&shared.slots);
        let each = plans.iter().zip(lights.iter_mut()).zip(slots.iter_mut());
        for (index, ((plan, light), slot)) in each.enumerate() {
            fn rgb(output: &Output, index: usize) -> &[u8] {
                output.light_at(index).unwrap_or_default()
            }
            let to = i64::from(scaled(plan.brightness, *level));
            if plan.stream {
                let Some(stream) = slot.stream.clone() else {
                    continue;
                };
                let painted = light.since.is_some();
                let scene = resample(rgb(now, index), plan.zones);
                let Some((colors, mix)) = colors(slot, light, entry.transition, scene) else {
                    continue;
                };
                let sent = stream.set_all(&colors);
                light.last = colors;
                let failed = sent
                    .err()
                    .map(|e| e.to_string())
                    .or_else(|| stream.error().map(|e| e.to_string()));
                if let Some(error) = failed {
                    fault(&shared.faults, &plan.device, &error);
                    if let Some(stream) = slot.stream.take() {
                        tokio::spawn(async move { stream.close().await });
                    }
                    continue;
                }
                // The brightness goes one frame after the first frame: the
                // channel shows the frame by then.
                if painted && std::mem::take(&mut light.dim) {
                    match mix.and_then(|mix| mix.from.map(|from| (from, mix.left))) {
                        Some((from, left)) => fade::ramp_level(sdk, &plan.device, (from, to), left),
                        None => spawn_send(shared, &plan.device, vec![Verb::Brightness(to)]),
                    }
                }
                continue;
            }
            let hold = held.get(&plan.device).copied();
            if hold == Some(Hold::Out) {
                continue;
            }
            let Some((colors, mix)) = colors(
                slot,
                light,
                entry.transition,
                resample(rgb(ahead, index), 1),
            ) else {
                continue;
            };
            let new = colors
                .first()
                .is_some_and(|c| changed(light.last.first().copied(), *c));
            if !light.pacer.due(t, beat, *last_beat, new) {
                continue;
            }
            if let Some(color) = colors.first() {
                let mut verbs = vec![Verb::Color(*color)];
                match mix.and_then(|mix| mix.from.map(|from| (from, mix.f))) {
                    Some((from, f)) if hold.is_none() => {
                        verbs.push(Verb::Brightness(level_at(from, to, f)));
                    }
                    None if std::mem::take(&mut light.dim) => verbs.push(Verb::Brightness(to)),
                    _ => {}
                }
                spawn_send(shared, &plan.device, verbs);
            }
            light.last = colors;
        }
    }

    fn stop(&mut self) {
        let shared = Arc::clone(&self.shared);
        let mut taken: Vec<(Option<Arc<SegmentStream>>, Option<Before>)> = lock(&shared.slots)
            .iter_mut()
            .map(|slot| (slot.stream.take(), slot.look.take()))
            .collect();
        let mut saved = std::mem::take(&mut *lock(&shared.saved));
        hold::keep_held(&mut saved, &self.held);
        let govee = lock(&shared.govee).clone();
        let blackout = self.entry.blackout;
        if let Some(govee) = &govee {
            for (status, outro) in self.outros(&mut taken, &mut saved) {
                let task = outro::play(Arc::clone(govee), outro, Arc::clone(&shared.faults));
                fade::run(&self.sdk, &status.id, &status, task);
            }
        }
        let streams: Vec<Arc<SegmentStream>> =
            taken.into_iter().filter_map(|(stream, _)| stream).collect();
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
