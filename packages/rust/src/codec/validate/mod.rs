//! Structural checks on a device file.
//!
//! The conventions in `devices/README.md` and `AGENTS.md`, made
//! machine-checkable and run in CI. They check the *shape* of a file, never
//! whether a device behaves that way.

use self::command::check_command;
use self::modes::check_mode_capabilities;
use self::roles::check_role_args;
use crate::codec::capabilities::groups_fit;
use crate::codec::catalog::{Command, Device, Mode, Role};
use crate::codec::measurements::REACTIVE_ZONES;

mod cloud;
mod command;
mod modes;
mod roles;

/// One thing wrong with a device file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The SKU the file declares.
    pub sku: String,
    /// Where it is, as `mode.command` or a bare field name.
    pub at: String,
    /// What is wrong.
    pub message: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}: {}", self.sku, self.at, self.message)
    }
}

/// Check one device file. An empty result means it is well-formed.
#[must_use]
pub fn device(device: &Device) -> Vec<Problem> {
    let mut problems = Vec::new();
    let at = |at: &str, message: String| Problem {
        sku: device.sku.clone(),
        at: at.to_owned(),
        message,
    };

    if device.sku.is_empty() {
        problems.push(at("sku", "empty".to_owned()));
    } else if device.sku != device.sku.to_uppercase() {
        problems.push(at("sku", "must be uppercase".to_owned()));
    }

    for alias in &device.candidate_aliases {
        if device.aliases.contains(alias) {
            problems.push(at(
                "candidate_aliases",
                format!("`{alias}` is also listed under `aliases`; it is either verified or not"),
            ));
        }
    }

    for mode in Mode::ALL {
        for (name, command) in device.commands.get(mode) {
            let at_command = format!("{mode}.{name}");
            problems.extend(
                check_command(mode, name, command)
                    .into_iter()
                    .map(|message| at(&at_command, message)),
            );
        }

        // The SDK picks these commands by role, so two claimants leave it with
        // nothing to pick.
        for role in Role::CLAIMABLE {
            let claimants: Vec<(&str, &Command)> = device.entries_for(mode, role).collect();
            if claimants.len() > 1 && !selectable(role, &claimants) {
                problems.push(at(
                    &mode.to_string(),
                    format!(
                        "`role: {role}` is claimed by {}; at most one command may claim a role, \
                         or each must give its selector a range that no other overlaps",
                        claimants
                            .iter()
                            .map(|(name, _)| *name)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ));
            }
            for (name, command) in claimants {
                problems.extend(
                    check_role_args(role, command)
                        .into_iter()
                        .map(|message| at(&format!("{mode}.{name}"), message)),
                );
            }
        }
    }

    for mode in Mode::ALL {
        problems.extend(
            check_mode_capabilities(device, mode)
                .into_iter()
                .map(|(field, message)| at(&format!("modes.{mode}.{field}"), message)),
        );
    }

    // The transport paces `ble` writes to this number, and a budget that
    // never releases a write looks like a device that stopped answering.
    if let Some(budget) = device.measurements.ble.write_budget_hz {
        if !budget.is_finite() || budget <= 0.0 {
            problems.push(at(
                "measurements.ble.write_budget_hz",
                format!("is {budget}; a budget must be finite and above zero"),
            ));
        } else if let Some(sustained) = device.measurements.ble.sustained_writes_hz
            && budget > sustained
        {
            problems.push(at(
                "measurements.ble.write_budget_hz",
                format!(
                    "is {budget}, above the {sustained} the unit sustained; a budget is at or under what was measured"
                ),
            ));
        }
    }

    if let (Some(measured), Some(declared)) = (
        device.measurements.native_pixels,
        device.capabilities.native_pixels(),
    ) && declared != measured
    {
        problems.push(at(
            "capabilities.segments.native_pixels",
            format!(
                "is {declared}, but `measurements.native_pixels` records {measured} on the unit measured"
            ),
        ));
    }

    if device.measurements.extra.contains_key(REACTIVE_ZONES)
        && device.measurements.reactive_zones().is_none()
    {
        problems.push(at(
            &format!("measurements.{REACTIVE_ZONES}"),
            "must be a zone count above zero".to_owned(),
        ));
    }

    problems.extend(groups(device));

    problems
}

fn groups(device: &Device) -> Vec<Problem> {
    let Some(groups) = device.capabilities.segment_groups() else {
        return Vec::new();
    };
    let message = match device.capabilities.native_pixels() {
        None => "states a group count, but `native_pixels` records no LED to group".to_owned(),
        Some(pixels) if !groups_fit(groups, pixels) => {
            format!("is {groups}, which is no group of the {pixels} LEDs declared")
        }
        Some(_) => return Vec::new(),
    };
    vec![Problem {
        sku: device.sku.clone(),
        at: "capabilities.segments.groups".to_owned(),
        message,
    }]
}

#[cfg(test)]
mod tests;

/// Each claimant bounds the selector of `role`, and no two ranges overlap.
fn selectable(role: Role, claimants: &[(&str, &Command)]) -> bool {
    let Some(selector) = role.selector() else {
        return false;
    };
    let mut ranges = Vec::new();
    for (_, command) in claimants {
        match command.range_of(selector) {
            Some(range) => ranges.push(range),
            None => return false,
        }
    }
    ranges.sort_unstable();
    ranges.windows(2).all(|pair| match pair {
        [[_, high], [low, _]] => high < low,
        _ => true,
    })
}
