//! A transition that runs outside of this module: the end of a Stage scene.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use govee_toolkit::{DeviceId, DeviceStatus};

use super::plan::Tone;
use super::{Running, Target, lock};
use crate::devices::Sdk;

/// Run `task` as the transition of `id`, in place of the one that runs:
/// [`Fades::stop`] aborts it. Meanwhile the status of the light gives the
/// values of `status`.
pub(crate) fn run<F>(sdk: &Arc<Sdk>, id: &DeviceId, status: &DeviceStatus, task: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let target = status
        .on
        .zip(status.brightness)
        .map(|(on, brightness)| Target {
            on,
            brightness,
            tone: tone_of(status),
        });
    spawn(sdk, id, target, task);
}

/// Ramp the brightness of `id` from `from` to `to` over `time`, as the
/// transition of the light. The light must be on. A stream that runs on the
/// light keeps its colors.
pub(crate) fn ramp(sdk: &Arc<Sdk>, id: &DeviceId, (from, to): (i64, i64), time: Duration) {
    let target = Target {
        on: true,
        brightness: to,
        tone: None,
    };
    let (held, light) = (Arc::clone(sdk), id.clone());
    let task = async move {
        if let Ok(govee) = held.get().await {
            super::ramp(held.fades(), &govee, &light, (from, to), None, time).await;
        }
    };
    spawn(sdk, id, Some(target), task);
}

pub(super) fn spawn<F>(sdk: &Arc<Sdk>, id: &DeviceId, target: Option<Target>, task: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let fades = sdk.fades();
    let run = fades.runs.fetch_add(1, Ordering::Relaxed);
    let mut running = lock(&fades.running);
    if let Some(old) = running.remove(id) {
        old.abort.abort();
    }
    let (held, light) = (Arc::clone(sdk), id.clone());
    let task = tokio::spawn(async move {
        task.await;
        held.fades().finished(&light, run);
    });
    running.insert(
        id.clone(),
        Running {
            run,
            abort: task.abort_handle(),
            target,
        },
    );
}

pub(super) fn tone_of(status: &DeviceStatus) -> Option<Tone> {
    match (status.color_temp_kelvin, status.color) {
        (Some(kelvin), _) if kelvin > 0 => Some(Tone::White(kelvin)),
        (_, Some(rgb)) => Some(Tone::Rgb(rgb)),
        _ => None,
    }
}
