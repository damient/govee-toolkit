//! The `modes:` table of a device file: what each mode reaches.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use super::Mode;
use crate::codec::capabilities::{ModeCapabilities, Reason};

/// How much of a device's capability set a mode reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Support {
    /// Every capability the hardware has.
    Full,
    /// Every capability the transport carries, which is less than the hardware
    /// has. A boundary of the transport, not work left on this device.
    Capped,
    /// A subset, listed in [`ModeSupport::capabilities`]. At least one
    /// capability out of reach is work left.
    Partial,
    /// The hardware does not do this mode. A claim, so set it only when
    /// somebody established it; not probed is [`Support::Unknown`].
    None,
    /// Nobody has probed this mode on this device. The default.
    ///
    /// A failed probe and an unimplemented feature look identical from
    /// outside, so the mode can still be enabled: that is how it gets
    /// probed.
    #[default]
    Unknown,
}

impl Support {
    /// Every level.
    pub const ALL: [Self; 5] = [
        Self::Full,
        Self::Capped,
        Self::Partial,
        Self::None,
        Self::Unknown,
    ];
}

impl fmt::Display for Support {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Full => "full",
            Self::Capped => "capped",
            Self::Partial => "partial",
            Self::None => "none",
            Self::Unknown => "unknown",
        })
    }
}

/// One entry of a device file's `modes:` table.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct ModeSupport {
    /// Support level.
    pub support: Support,
    /// Capabilities reachable in this mode.
    pub capabilities: ModeCapabilities,
    /// Capabilities this mode does not reach, each with a reason. With
    /// `capabilities` it must cover the hardware's whole set.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub unreachable: BTreeMap<String, Reason>,
    /// Free-form notes.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
}

/// A device file's `modes:` table.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Modes {
    /// `lan` support.
    pub lan: ModeSupport,
    /// `ble` support.
    pub ble: ModeSupport,
    /// `cloud` support.
    pub cloud: ModeSupport,
}

impl Modes {
    /// The entry for `mode`.
    #[must_use]
    pub fn get(&self, mode: Mode) -> &ModeSupport {
        match mode {
            Mode::Lan => &self.lan,
            Mode::Ble => &self.ble,
            Mode::Cloud => &self.cloud,
        }
    }
}
