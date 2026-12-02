//! The lights of the room over `lan`: one `SegmentStream` per light that
//! has segments, and a color for a bulb. The stop puts back what each
//! light showed before.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::future::join_all;
use govee_toolkit::stream::{Resolution, SegmentStream, StreamOptions};
use govee_toolkit::{DeviceId, Filter, Govee, Verb};

use super::engine::Fault;
use super::lights::{LightPlan, Lights, Pacer, resample};
use crate::devices::{MODE, Sdk};
use crate::stage::Output;

/// How long black holds before the streams close.
const HOLD: Duration = Duration::from_millis(200);

const BLACK: [u8; 3] = [0, 0, 0];

/// What a light showed before `play`: the state of a bulb, the brightness
/// and the power of a light that streams.
#[derive(Debug, Clone)]
struct Saved {
    device: DeviceId,
    verbs: Vec<Verb>,
}

#[derive(Debug, Default)]
struct Shared {
    govee: Mutex<Option<Arc<Govee>>>,
    /// One per plan, `Some` while the stream is open.
    streams: Mutex<Vec<Option<Arc<SegmentStream>>>>,
    saved: Mutex<Vec<Saved>>,
    faults: Mutex<Vec<Fault>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    fn fault(&self, device: &DeviceId, error: &dyn std::fmt::Display) {
        lock(&self.faults).push(Fault {
            light: Some(device.to_string()),
            effect: None,
            error: error.to_string(),
        });
    }
}

#[derive(Debug)]
pub(crate) struct Lan {
    sdk: Arc<Sdk>,
    plans: Vec<LightPlan>,
    shared: Arc<Shared>,
    pacers: Vec<Pacer>,
    /// The time of the last beat of the music: a bulb follows the beats
    /// until then.
    last_beat: Option<f64>,
}

impl Lan {
    pub(crate) fn new(sdk: Arc<Sdk>, plans: Vec<LightPlan>, last_beat: Option<f64>) -> Self {
        Self {
            pacers: vec![Pacer::default(); plans.len()],
            shared: Arc::new(Shared {
                streams: Mutex::new(vec![None; plans.len()]),
                ..Shared::default()
            }),
            sdk,
            plans,
            last_beat,
        }
    }
}

/// The verbs that put a light back as `status` shows it. The disarm puts
/// back the color of a light that streams, so it gets its brightness and
/// its power alone: the lamp drops a third command sent back to back.
async fn saved(govee: &Govee, device: &DeviceId, stream: bool) -> Option<Saved> {
    let status = govee.device(device, Some(MODE)).ok()?.status().await.ok()?;
    let mut verbs = Vec::new();
    if stream {
        verbs.extend(status.brightness.map(Verb::Brightness));
        if status.on == Some(false) {
            verbs.push(Verb::Power(false));
        }
        return Some(Saved {
            device: device.clone(),
            verbs,
        });
    }
    if status.on == Some(true) {
        verbs.extend(status.brightness.map(Verb::Brightness));
        match (status.color, status.color_temp_kelvin) {
            (_, Some(kelvin)) if kelvin > 0 => verbs.push(Verb::ColorTemp(kelvin)),
            (Some(color), _) => verbs.push(Verb::Color(color)),
            _ => {}
        }
    }
    verbs.extend(status.on.map(Verb::Power));
    Some(Saved {
        device: device.clone(),
        verbs,
    })
}

async fn apply(shared: &Shared, govee: &Govee, device: &DeviceId, verbs: Vec<Verb>) {
    let applied = match govee
        .devices(Filter::ids([device.clone()]), Some(MODE))
        .await
    {
        Ok(devices) => devices.apply(verbs).await,
        Err(error) => return shared.fault(device, &error),
    };
    if let Some((_, error)) = applied.failures().next() {
        shared.fault(device, error);
    }
}

async fn open_one(shared: Arc<Shared>, govee: Arc<Govee>, index: usize, plan: LightPlan) {
    // Before the arm: a lamp answers no status while its channel is armed.
    if let Some(saved) = saved(&govee, &plan.device, plan.stream).await {
        lock(&shared.saved).push(saved);
    }
    let mut verbs = vec![
        Verb::Power(true),
        Verb::Brightness(i64::from(plan.brightness)),
    ];
    if !plan.stream {
        verbs.push(Verb::Color(BLACK));
        return apply(&shared, &govee, &plan.device, verbs).await;
    }
    apply(&shared, &govee, &plan.device, verbs).await;
    let options = StreamOptions {
        resolution: Resolution::Exact(u16::try_from(plan.zones).unwrap_or(u16::MAX)),
        rate: plan.rate,
        gradient: plan.gradient,
    };
    let opened = match govee.device(&plan.device, Some(MODE)) {
        Ok(handle) => handle.open_stream(options).await,
        Err(error) => Err(error),
    };
    match opened.and_then(|stream| stream.fill(BLACK).map(|()| stream)) {
        Ok(stream) => {
            if let Some(slot) = lock(&shared.streams).get_mut(index) {
                *slot = Some(Arc::new(stream));
            }
        }
        Err(error) => shared.fault(&plan.device, &error),
    }
}

impl Lights for Lan {
    fn open(&mut self) {
        let (sdk, shared, plans) = (
            Arc::clone(&self.sdk),
            Arc::clone(&self.shared),
            self.plans.clone(),
        );
        tokio::spawn(async move {
            let govee = match sdk.get().await {
                Ok(govee) => govee,
                Err(error) => {
                    for plan in &plans {
                        shared.fault(&plan.device, &error);
                    }
                    return;
                }
            };
            *lock(&shared.govee) = Some(Arc::clone(&govee));
            let each = plans.into_iter().enumerate().map(|(index, plan)| {
                open_one(Arc::clone(&shared), Arc::clone(&govee), index, plan)
            });
            join_all(each).await;
        });
    }

    fn frame(&mut self, t: f64, output: &Output, beat: Option<u32>) {
        let last_beat = self.last_beat;
        let mut streams = lock(&self.shared.streams);
        for (index, plan) in self.plans.iter().enumerate() {
            let rgb = output.light(plan.device.as_str()).unwrap_or_default();
            if plan.stream {
                let Some(slot) = streams.get_mut(index) else {
                    continue;
                };
                let Some(stream) = slot.as_ref() else {
                    continue;
                };
                let sent = stream.set_all(&resample(rgb, plan.zones));
                let failed = sent
                    .err()
                    .map(|e| e.to_string())
                    .or_else(|| stream.error().map(|e| e.to_string()));
                if let Some(error) = failed {
                    self.shared.fault(&plan.device, &error);
                    if let Some(stream) = slot.take() {
                        tokio::spawn(async move { stream.close().await });
                    }
                }
                continue;
            }
            let due = self
                .pacers
                .get_mut(index)
                .is_some_and(|pacer| pacer.due(t, beat, last_beat));
            let govee = lock(&self.shared.govee).clone();
            if let (true, Some(govee), Some(color)) = (due, govee, resample(rgb, 1).first()) {
                let (shared, device, color) =
                    (Arc::clone(&self.shared), plan.device.clone(), *color);
                tokio::spawn(async move {
                    apply(&shared, &govee, &device, vec![Verb::Color(color)]).await;
                });
            }
        }
    }

    fn stop(&mut self) {
        let shared = Arc::clone(&self.shared);
        let streams: Vec<Arc<SegmentStream>> = lock(&shared.streams)
            .iter_mut()
            .filter_map(Option::take)
            .collect();
        let saved = std::mem::take(&mut *lock(&shared.saved));
        let govee = lock(&shared.govee).clone();
        tokio::spawn(async move {
            for stream in &streams {
                let _ = stream.fill(BLACK);
            }
            tokio::time::sleep(HOLD).await;
            join_all(streams.iter().map(|stream| stream.close())).await;
            if let Some(govee) = govee {
                let (shared, govee) = (&shared, &govee);
                let each = saved.into_iter().map(|light| async move {
                    apply(shared, govee, &light.device, light.verbs).await;
                });
                join_all(each).await;
            }
        });
    }

    fn faults(&mut self) -> Vec<Fault> {
        std::mem::take(&mut *lock(&self.shared.faults))
    }
}
