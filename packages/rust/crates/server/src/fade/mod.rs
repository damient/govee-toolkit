//! Transitions of `POST /api/apply`. A transition runs in the background,
//! one at a time for each light. Each change that reaches a light stops the
//! transition that runs on it. The status of a light during a transition is
//! its target: no value in between is kept or shown.

mod adopt;
pub(crate) mod plan;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use adopt::tone_of;
pub(crate) use adopt::{ramp as ramp_level, run};
use govee_toolkit::codec::Device;
use govee_toolkit::{DeviceId, Govee, Mode, Supported, Verb, scene_tones, scenes};
pub(crate) use plan::Want;
use plan::{Plan, Segment, Start, Tone};
use serde_json::{Map, Value, json};
use tokio::task::AbortHandle;
use tokio::time::Instant;

use crate::change;
use crate::devices::{MODE, Sdk};

/// The longest transition that a client can set, in milliseconds.
pub(crate) const MAX_MS: u16 = 3000;
/// The time between two commands of a ramp: 20 values a second. A light
/// with a longer command gap gets fewer.
const STEP: Duration = Duration::from_millis(50);

/// What the status of a light gives while its transition runs.
#[derive(Debug, Clone, Copy)]
struct Target {
    on: bool,
    brightness: i64,
    tone: Option<Tone>,
}

#[derive(Debug)]
struct Running {
    run: u64,
    abort: AbortHandle,
    /// `None` when the status of the light gave no target.
    target: Option<Target>,
}

#[derive(Debug, Default)]
pub(crate) struct Fades {
    running: Mutex<HashMap<DeviceId, Running>>,
    /// The level of each light before its last power off with a transition.
    /// Lost when the server stops.
    kept: Mutex<HashMap<DeviceId, i64>>,
    /// When the server last sent a command of a transition, or a change, to
    /// each light: the next one waits the command gap of the light.
    sent: Mutex<HashMap<DeviceId, Instant>>,
    runs: AtomicU64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Fades {
    /// Stop the transition of `id`. Call it before each other change of the
    /// light.
    pub(crate) fn stop(&self, id: &DeviceId) {
        if let Some(running) = lock(&self.running).remove(id) {
            running.abort.abort();
        }
    }

    /// Mark a command sent to each light of `ids` now.
    pub(crate) fn sent(&self, ids: &[DeviceId]) {
        let now = Instant::now();
        let mut sent = lock(&self.sent);
        for id in ids {
            sent.insert(id.clone(), now);
        }
    }

    /// Wait until the command gap of each light of `ids` has passed since
    /// its last command.
    pub(crate) async fn settle(&self, govee: &Govee, ids: &[DeviceId]) {
        let ready = {
            let sent = lock(&self.sent);
            ids.iter()
                .filter_map(|id| sent.get(id).map(|at| *at + gap(govee, id)))
                .max()
        };
        if let Some(ready) = ready {
            tokio::time::sleep_until(ready).await;
        }
    }

    pub(crate) fn kept(&self, id: &DeviceId) -> Option<i64> {
        lock(&self.kept).get(id).copied()
    }

    pub(crate) fn forget(&self, id: &DeviceId) {
        lock(&self.kept).remove(id);
    }

    fn finished(&self, id: &DeviceId, run: u64) {
        let mut running = lock(&self.running);
        if running.get(id).is_some_and(|entry| entry.run == run) {
            running.remove(id);
        }
    }

    /// Put the target of a running transition, or the kept level of a light
    /// that is off, in a status record.
    pub(crate) fn status(&self, id: &DeviceId, fields: &mut Map<String, Value>) {
        if let Some(target) = lock(&self.running)
            .get(id)
            .and_then(|running| running.target)
        {
            fields.insert("on".to_owned(), json!(target.on));
            fields.insert("brightness".to_owned(), json!(target.brightness));
            match target.tone {
                Some(Tone::Rgb(rgb)) => {
                    fields.insert(
                        "color".to_owned(),
                        json!(govee_toolkit::codec::coerce::hex(rgb)),
                    );
                    fields.insert("color_temp_kelvin".to_owned(), json!(0));
                }
                Some(Tone::White(kelvin)) => {
                    fields.insert("color_temp_kelvin".to_owned(), json!(kelvin));
                }
                None => {}
            }
            return;
        }
        let off = fields.get("on") == Some(&Value::Bool(false));
        if let Some(level) = self.kept(id).filter(|_| off) {
            fields.insert("brightness".to_owned(), json!(level));
        }
    }
}

/// Start a transition on each light of `ids` that has one. Answer the lights
/// that took it: the caller sends the change at once to the others. A light
/// that does not answer its status gets no transition.
pub(crate) async fn launch(
    sdk: &Arc<Sdk>,
    ids: &[DeviceId],
    want: &Want,
    time: Duration,
) -> Vec<DeviceId> {
    let reads = ids
        .iter()
        .map(|id| async move { (id, start_of(sdk, id, want).await) });
    let starts = futures_util::future::join_all(reads).await;
    let mut taken = Vec::new();
    for (id, start) in starts {
        let Some((start, low, main)) = start else {
            continue;
        };
        let want = Want {
            main,
            ..want.clone()
        };
        let Some(plan) = plan::plan(start, &want, time, low, sdk.fades().kept(id)) else {
            continue;
        };
        begin(sdk, id, start, &want, plan);
        taken.push(id.clone());
    }
    taken
}

/// After a change sent at once: a power on with no brightness comes back to
/// the kept level, and a brightness replaces it.
pub(crate) async fn resume(
    sdk: &Sdk,
    govee: &Govee,
    ids: &[DeviceId],
    set: &change::Set,
    applied: &govee_toolkit::Applied,
) {
    let failed: Vec<&DeviceId> = applied.failures().map(|(id, _)| id).collect();
    for id in ids.iter().filter(|id| !failed.contains(id)) {
        if set.brightness.is_some() {
            sdk.fades().forget(id);
        } else if set.power == Some(true)
            && let Some(level) = sdk.fades().kept(id)
        {
            sdk.fades().forget(id);
            send(sdk.fades(), govee, id, vec![Verb::Brightness(level)], None).await;
        }
    }
}

/// The status of the light, its lowest level, and the main color of the look
/// of `want`.
async fn start_of(sdk: &Sdk, id: &DeviceId, want: &Want) -> Option<(Start, i64, Option<[u8; 3]>)> {
    let govee = sdk.get().await.ok()?;
    let handle = govee.device(id, Some(MODE)).ok()?;
    let call = handle.resolve().ok()?;
    let low = Supported::of(call.spec(), call.mode())
        .brightness
        .map_or(1, |[lo, _]| lo.max(1));
    let main = main_of(want, call.sku(), call.spec(), call.mode()).await;
    let status = call.status().await.ok()?;
    let tone = tone_of(&status);
    let start = Start {
        on: status.on?,
        brightness: status.brightness?,
        tone,
        look: sdk.shown().get(id).is_some(),
    };
    Some((start, low, main))
}

/// The main color of a drawing, of a paint of zones, or of the palette of a
/// scene in the cached library. `None` for a music effect, and for a scene
/// with no palette.
async fn main_of(want: &Want, sku: &str, device: &Device, mode: Mode) -> Option<[u8; 3]> {
    if let Some(draw) = &want.draw {
        return plan::main(draw);
    }
    for verb in &want.look {
        let (query, hue) = match verb {
            Verb::Segment(painting) => return plan::main(&painting.colors),
            Verb::Scene(query) => (query.clone(), 0),
            Verb::SceneHue(query, hue) => (query.clone(), *hue),
            _ => continue,
        };
        let (sku, device) = (sku.to_owned(), device.clone());
        let palette = tokio::task::spawn_blocking(move || {
            let library = scenes::load(&sku).ok()?;
            let scene = scenes::find(&sku, &library, &query).ok()?;
            let tones = scene_tones(&device, mode, scene);
            tones
                .into_iter()
                .find(|tone| tone.hue == hue)
                .map(|tone| tone.colors)
        });
        return plan::main(&palette.await.ok()??);
    }
    None
}

fn begin(sdk: &Arc<Sdk>, id: &DeviceId, start: Start, want: &Want, plan: Plan) {
    let fades = sdk.fades();
    match plan.keep {
        Some(level) => {
            lock(&fades.kept).insert(id.clone(), level);
        }
        None if start.on || want.power == Some(true) => fades.forget(id),
        None => {}
    }
    let target = Target {
        on: want.power.unwrap_or(start.on),
        brightness: plan
            .keep
            .or(want.brightness)
            .unwrap_or_else(|| final_level(&plan, start)),
        tone: want.tone.or(start.tone),
    };
    let run = fades.runs.fetch_add(1, Ordering::Relaxed);
    let mut running = lock(&fades.running);
    if let Some(old) = running.remove(id) {
        old.abort.abort();
    }
    let task = tokio::spawn(play(Arc::clone(sdk), id.clone(), plan.segments, run));
    running.insert(
        id.clone(),
        Running {
            run,
            abort: task.abort_handle(),
            target: Some(target),
        },
    );
}

/// The level at the end of the last ramp.
fn final_level(plan: &Plan, start: Start) -> i64 {
    plan.segments
        .iter()
        .rev()
        .find_map(|segment| match segment {
            Segment::Ramp { to, .. } => Some(*to),
            Segment::Send { .. } => None,
        })
        .unwrap_or(start.brightness)
}

fn gap(govee: &Govee, id: &DeviceId) -> Duration {
    govee
        .device(id, Some(MODE))
        .and_then(|handle| handle.command_gap())
        .unwrap_or(STEP)
}

/// A light that fails a command takes no later step.
async fn play(sdk: Arc<Sdk>, id: DeviceId, segments: Vec<Segment>, run: u64) {
    if let Ok(govee) = sdk.get().await {
        let fades = sdk.fades();
        for segment in segments {
            let sent = match segment {
                Segment::Send { verbs, draw } => {
                    send(fades, &govee, &id, verbs, draw.as_deref()).await
                }
                Segment::Ramp {
                    from,
                    to,
                    tones,
                    time,
                } => ramp(fades, &govee, &id, (from, to), tones, time).await,
            };
            if !sent {
                break;
            }
        }
    }
    sdk.fades().finished(&id, run);
}

/// Waits the command gap of the light behind its last command.
async fn send(
    fades: &Fades,
    govee: &Govee,
    id: &DeviceId,
    verbs: Vec<Verb>,
    draw: Option<&[[u8; 3]]>,
) -> bool {
    if verbs.is_empty() && draw.is_none() {
        return true;
    }
    let ids = [id.clone()];
    fades.settle(govee, &ids).await;
    let sent = change::send(govee, ids.to_vec(), verbs, draw).await;
    fades.sent(&ids);
    match sent {
        Ok((applied, drawn)) => {
            applied.failures().next().is_none() && drawn.iter().all(|done| done.result.is_ok())
        }
        Err(_) => false,
    }
}

/// One command a step. When the brightness and the tone both move, they
/// take turns. The values follow the clock: a slow step skips values, it does
/// not stretch the ramp. The ramp ends when the light holds both end values.
async fn ramp(
    fades: &Fades,
    govee: &Govee,
    id: &DeviceId,
    (from, to): (i64, i64),
    tones: Option<(Tone, Tone)>,
    time: Duration,
) -> bool {
    let tick = STEP.max(gap(govee, id));
    let started = Instant::now();
    let (mut level_sent, mut tone_sent) = (None, None);
    let mut tone_last = false;
    let mut step = 1_u32;
    loop {
        let f = if time.is_zero() {
            1.0
        } else {
            (started.elapsed().as_secs_f64() / time.as_secs_f64()).min(1.0)
        };
        let level = plan::level(from, to, f);
        let tone = tones.and_then(|(a, b)| a.mix(b, f));
        let level_due = level_sent != Some(level);
        let tone_due = tone.is_some() && tone != tone_sent;
        if !level_due && !tone_due && f >= 1.0 {
            return true;
        }
        if level_due || tone_due {
            tone_last = tone_due && (!level_due || !tone_last);
            let verb = if tone_last {
                tone_sent = tone;
                tone.map(Tone::verb)
            } else {
                level_sent = Some(level);
                Some(Verb::Brightness(level))
            };
            if !send(fades, govee, id, verb.into_iter().collect(), None).await {
                return false;
            }
        }
        tokio::time::sleep_until(started + tick * step).await;
        step += 1;
    }
}
