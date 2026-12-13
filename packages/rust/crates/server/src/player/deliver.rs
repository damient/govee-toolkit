//! What `lan.rs` and `commands.rs` share.

use std::fmt;
use std::sync::Mutex;

use govee_toolkit::{DeviceId, DeviceStatus, Govee, Verb};

use super::engine::Fault;
use crate::change;
pub(super) use crate::sync::lock;

pub(super) fn fault(faults: &Mutex<Vec<Fault>>, device: &DeviceId, error: &dyn fmt::Display) {
    lock(faults).push(Fault {
        light: Some(device.to_string()),
        effect: None,
        error: error.to_string(),
    });
}

/// Applies `verbs`, then draws `colors`. The first failure goes to `faults`.
pub(super) async fn send(
    govee: &Govee,
    device: &DeviceId,
    faults: &Mutex<Vec<Fault>>,
    verbs: Vec<Verb>,
    colors: Option<&[[u8; 3]]>,
) {
    match change::send(govee, vec![device.clone()], verbs, colors).await {
        Ok((applied, drawn)) => {
            let failed = applied
                .failures()
                .map(|(_, error)| error.to_string())
                .chain(
                    drawn
                        .iter()
                        .filter_map(|done| done.result.as_ref().err().map(ToString::to_string)),
                );
            if let Some(error) = failed.into_iter().next() {
                fault(faults, device, &error);
            }
        }
        Err(error) => fault(faults, device, &error),
    }
}

/// The verbs that put back what a stream does not: the disarm restores the
/// color, and the lamp drops a third command sent back to back.
pub(crate) fn stream_restore_verbs(status: &DeviceStatus) -> Vec<Verb> {
    let mut verbs: Vec<Verb> = status
        .brightness
        .map(Verb::Brightness)
        .into_iter()
        .collect();
    if status.on == Some(false) {
        verbs.push(Verb::Power(false));
    }
    verbs
}

/// The verbs that put a light back as `status` shows it.
pub(super) fn restore_verbs(status: &DeviceStatus) -> Vec<Verb> {
    let mut verbs = Vec::new();
    if status.on == Some(true) {
        verbs.extend(status.brightness.map(Verb::Brightness));
        match (status.color_temp_kelvin, status.color) {
            (Some(kelvin), _) if status.is_white() => verbs.push(Verb::ColorTemp(kelvin)),
            (_, Some(color)) => verbs.push(Verb::Color(color)),
            _ => {}
        }
    }
    verbs.extend(status.on.map(Verb::Power));
    verbs
}
