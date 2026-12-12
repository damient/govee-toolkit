//! The opening of each light: its state before the scene, its power, its
//! stream.

use std::sync::Arc;

use govee_toolkit::stream::{Resolution, SegmentStream, StreamOptions};
use govee_toolkit::{DeviceId, DeviceStatus, Govee, Verb};

use super::{BLACK, Intro, Saved, Shared};
use crate::devices::MODE;
use crate::player::deliver::{fault, lock, restore_verbs, send};
use crate::player::lights::LightPlan;
use crate::player::palettes::SceneLibrary;
use crate::player::start::Before;
use crate::shown::Look;

/// What `open_one` needs beside the plan.
pub(super) struct Opening {
    pub(super) blackout: bool,
    /// The scene comes in from the look before it.
    pub(super) fades: bool,
    pub(super) look: Option<Look>,
    pub(super) library: Option<SceneLibrary>,
}

async fn status(govee: &Govee, device: &DeviceId) -> Option<DeviceStatus> {
    govee.device(device, Some(MODE)).ok()?.status().await.ok()
}

/// A light that streams gets brightness and power only: the disarm puts back
/// its color, and the lamp drops a third command sent back to back.
fn saved(status: &DeviceStatus, stream: bool) -> Saved {
    let verbs = if stream {
        let mut verbs: Vec<Verb> = status
            .brightness
            .map(Verb::Brightness)
            .into_iter()
            .collect();
        if status.on == Some(false) {
            verbs.push(Verb::Power(false));
        }
        verbs
    } else {
        restore_verbs(status)
    };
    Saved {
        device: status.id.clone(),
        verbs,
        status: status.clone(),
    }
}

pub(super) async fn open_one(
    shared: Arc<Shared>,
    govee: Arc<Govee>,
    index: usize,
    plan: LightPlan,
    opening: Opening,
) {
    let blackout = opening.blackout;
    // Before the arm: a lamp answers no status while its channel is armed.
    let status = status(&govee, &plan.device).await;
    if lock(&shared.out).contains(&plan.device) {
        return;
    }
    let on = status.as_ref().and_then(|status| status.on);
    if let Some(status) = &status {
        lock(&shared.saved).push(saved(status, plan.stream));
    }
    if opening.fades {
        let zones = if plan.stream { plan.zones } else { 1 };
        let before = status.as_ref().and_then(|status| {
            let library = opening.library.as_ref();
            Before::of(
                status,
                opening.look.as_ref(),
                library,
                zones,
                plan.brightness,
            )
        });
        if let Some(slot) = lock(&shared.looks).get_mut(index) {
            slot.clone_from(&before);
        }
        if let Some(intro) = lock(&shared.intros).get_mut(index) {
            *intro = before.map_or(Intro::Scene, Intro::Look);
        }
    }
    let mut verbs = Vec::new();
    if blackout || on != Some(true) {
        verbs.push(Verb::Power(true));
    }
    if blackout {
        verbs.push(Verb::Brightness(i64::from(plan.brightness)));
        if !plan.stream {
            verbs.push(Verb::Color(BLACK));
        }
    }
    if !verbs.is_empty() {
        send(&govee, &plan.device, &shared.faults, verbs, None).await;
    }
    if !plan.stream {
        return;
    }
    let options = StreamOptions {
        resolution: Resolution::Exact(u16::try_from(plan.zones).unwrap_or(u16::MAX)),
        rate: plan.rate,
        gradient: plan.gradient,
    };
    let opened = match govee.device(&plan.device, Some(MODE)) {
        Ok(handle) => handle.open_stream(options).await,
        Err(error) => Err(error),
    };
    let painted = |stream: SegmentStream| {
        if blackout {
            stream.fill(BLACK)?;
        }
        Ok(stream)
    };
    match opened.and_then(painted) {
        Ok(stream) if lock(&shared.out).contains(&plan.device) => {
            let _ = stream.close().await;
        }
        Ok(stream) => {
            if let Some(slot) = lock(&shared.streams).get_mut(index) {
                *slot = Some(Arc::new(stream));
            }
        }
        Err(error) => fault(&shared.faults, &plan.device, &error),
    }
}
