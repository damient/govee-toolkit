//! What `lan.rs` and `commands.rs` share: send verbs to one light, record
//! the fault of a light, and the verbs that put a light back.

use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

use govee_toolkit::{DeviceId, DeviceStatus, Govee, Verb};

use super::engine::Fault;
use crate::change;

pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn fault(faults: &Mutex<Vec<Fault>>, device: &DeviceId, error: &dyn fmt::Display) {
    lock(faults).push(Fault {
        light: Some(device.to_string()),
        effect: None,
        error: error.to_string(),
    });
}

/// Applies `verbs` to `device`, then draws `colors`. The first failure
/// goes to `faults`.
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

/// The verbs that put a light back as `status` shows it: the power, and
/// when it is on, the brightness and the white or the color.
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
