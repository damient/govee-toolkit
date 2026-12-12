//! Numbers taken from one physical unit.
//!
//! Segment count, native resolution and sustainable frame rate depend on the
//! LENGTH of the unit, not only on its SKU, so each is an observation and not
//! a property of the model. Nothing here is derived: an absent number stays
//! absent. See `docs/protocol/lan.md` 2.3 and 2.7.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::codec::catalog::Mode;

/// A conservative default, not a measurement: the one unit anybody probed
/// needed between 20 and 50 ms. [`Measurements::arm_settle_ms`] wins over it.
const DEFAULT_ARM_SETTLE: Duration = Duration::from_millis(50);

/// A conservative default, not a measurement: one command gap of `lan`.
/// [`Measurements::disarm_settle_ms`] wins over it.
const DEFAULT_DISARM_SETTLE: Duration = Duration::from_millis(50);

/// The key of [`Measurements::reactive_zones`]. It stays in
/// [`Measurements::extra`], so the struct keeps its fields.
pub(crate) const REACTIVE_ZONES: &str = "reactive_zones";

/// One row of `measurements.frame_rate`: how fast one physical unit accepts
/// segment frames at a given zone count.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct FrameRate {
    /// Zones the frames carried.
    pub zones: u32,
    /// Size of the raw frame at that zone count, in bytes.
    pub payload_bytes: Option<u32>,
    /// Highest rate the unit sustained without visible stutter, in hertz.
    pub clean_hz: f64,
    /// Rate at which it began to break up, in hertz.
    pub breaks_at_hz: Option<f64>,
}

/// Sustainable segment frame rates, as a device file records them.
///
/// A bare list is the `lan` table; a mapping records one table per mode. A
/// rate measured over one mode says nothing about another.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum FrameRates {
    /// Rows measured over `lan`.
    Lan(Vec<FrameRate>),
    /// Rows measured per mode.
    ByMode(BTreeMap<Mode, Vec<FrameRate>>),
}

impl FrameRates {
    /// Whether nobody measured a rate, over any mode.
    fn is_empty(&self) -> bool {
        match self {
            Self::Lan(rows) => rows.is_empty(),
            Self::ByMode(by_mode) => by_mode.values().all(Vec::is_empty),
        }
    }
}

impl Default for FrameRates {
    fn default() -> Self {
        Self::Lan(Vec::new())
    }
}

impl FrameRates {
    /// The rows measured over `mode`, empty when nobody measured it there.
    #[must_use]
    pub fn rows(&self, mode: Mode) -> &[FrameRate] {
        match self {
            Self::Lan(rows) if mode == Mode::Lan => rows,
            Self::Lan(_) => &[],
            Self::ByMode(by_mode) => by_mode.get(&mode).map_or(&[], Vec::as_slice),
        }
    }
}

/// The `measurements.ble` block: what one unit did over Bluetooth.
///
/// The `ble` transport paces its writes to [`Ble::write_budget_hz`], and holds
/// a link open for [`Ble::write_drain_ms`] before it drops it. It reads no
/// other field here.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Ble {
    /// Round trip of one read, in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read_round_trip_ms: Option<f64>,
    /// Writes per second the unit held over seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sustained_writes_hz: Option<f64>,
    /// Writes per second the transport paces itself to, at or under
    /// `sustained_writes_hz`. [`crate::codec::validate`] checks that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub write_budget_hz: Option<f64>,
    /// How long a link must stay open after a write, in milliseconds, for the
    /// frame to leave.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub write_drain_ms: Option<u64>,
    /// Frames in one burst that left the firmware unresponsive. The count
    /// that broke the unit, never a burst allowance.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burst_frames_before_stall: Option<u32>,
    /// How long the firmware stayed unresponsive after such a burst, in
    /// seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub burst_recovery_s: Option<f64>,
    /// Zones the unit addressed by mask over this mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub addressable_zones: Option<u32>,
    /// How long the firmware held a colour from the host channel before it
    /// returned to its stored state, in milliseconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render_hold_ms: Option<u64>,
    /// Everything else the block records.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Ble {
    /// Whether the block records nothing.
    fn is_empty(&self) -> bool {
        self.read_round_trip_ms.is_none()
            && self.sustained_writes_hz.is_none()
            && self.write_budget_hz.is_none()
            && self.write_drain_ms.is_none()
            && self.burst_frames_before_stall.is_none()
            && self.burst_recovery_s.is_none()
            && self.addressable_zones.is_none()
            && self.render_hold_ms.is_none()
            && self.extra.is_empty()
    }
}

/// Numbers taken from one physical unit. A field that `devices/schema.yaml`
/// does not name lands in [`Measurements::extra`].
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Measurements {
    /// Length of the unit the numbers were taken on, in metres.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_length_m: Option<f64>,
    /// Addressable LEDs counted on that unit.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_pixels: Option<u32>,
    /// Every zone count at which the rendering of this unit refines. The
    /// firmware groups the LEDs into blocks to serve the count a frame asks
    /// for, so a count between two of these values renders as the lower one.
    /// Empty where nobody swept the counts. See `docs/protocol/lan.md` 2.3.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub resolution_changepoints: Vec<u32>,
    /// Sustainable segment frame rates, by mode and zone count.
    #[serde(skip_serializing_if = "FrameRates::is_empty")]
    pub frame_rate: FrameRates,
    /// How long the firmware needs after the arming frame before it renders a
    /// paint, in milliseconds. The channel accepts the paint either way and
    /// answers nothing, so a frame sent too early is lost in silence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arm_settle_ms: Option<u64>,
    /// How long the firmware needs after the disarming frame before it takes
    /// a command, in milliseconds. A command sent earlier can be lost in
    /// silence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disarm_settle_ms: Option<u64>,
    /// Per mode, in milliseconds: how long the unit reports its previous state
    /// after a command.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub status_settle_ms: BTreeMap<Mode, u64>,
    /// Per mode, in milliseconds: the shortest wait between two commands to
    /// the unit with which it lost none.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub command_gap_ms: BTreeMap<Mode, u64>,
    /// What one unit did over `ble`.
    #[serde(skip_serializing_if = "Ble::is_empty")]
    pub ble: Ble,
    /// Everything else the file records.
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Measurements {
    /// The measured rate for `zones` over `mode`, in hertz, or `None` if
    /// nothing was measured on this unit for that mode.
    ///
    /// The smallest row that covers `zones`, or the largest row past that.
    /// The ceiling only falls as frames grow, so the largest row is an
    /// observed floor and not an extrapolation.
    #[must_use]
    pub fn clean_hz(&self, mode: Mode, zones: u32) -> Option<f64> {
        let rows = self.frame_rate.rows(mode);
        rows.iter()
            .filter(|row| row.zones >= zones)
            .min_by_key(|row| row.zones)
            .or_else(|| rows.iter().max_by_key(|row| row.zones))
            .map(|row| row.clean_hz)
    }

    /// The delay after the arming frame, from
    /// [`Measurements::arm_settle_ms`]. Where nobody measured it, a
    /// conservative 50 ms. Never zero: a paint sent too early is dropped in
    /// silence.
    #[must_use]
    pub fn arm_settle(&self) -> Duration {
        self.arm_settle_ms
            .map_or(DEFAULT_ARM_SETTLE, Duration::from_millis)
    }

    /// The delay after the disarming frame, from
    /// [`Measurements::disarm_settle_ms`]. Where nobody measured it, a
    /// conservative 50 ms.
    #[must_use]
    pub fn disarm_settle(&self) -> Duration {
        self.disarm_settle_ms
            .map_or(DEFAULT_DISARM_SETTLE, Duration::from_millis)
    }

    /// [`Measurements::status_settle_ms`] for `mode`. `None` where unmeasured.
    #[must_use]
    pub fn status_settle(&self, mode: Mode) -> Option<Duration> {
        self.status_settle_ms
            .get(&mode)
            .map(|ms| Duration::from_millis(*ms))
    }

    /// [`Measurements::command_gap_ms`] for `mode`. `None` where unmeasured.
    #[must_use]
    pub fn command_gap(&self, mode: Mode) -> Option<Duration> {
        self.command_gap_ms
            .get(&mode)
            .map(|ms| Duration::from_millis(*ms))
    }

    /// The largest count at or under `zones` that renders differently from the
    /// one before it. `None` where nobody swept the counts. A value smaller
    /// than `zones` says the unit cannot show the two counts apart.
    #[must_use]
    pub fn renders_as(&self, zones: u32) -> Option<u32> {
        self.resolution_changepoints
            .iter()
            .filter(|point| **point <= zones)
            .max()
            .copied()
            .or_else(|| self.resolution_changepoints.iter().min().copied())
    }

    /// `reactive_zones`: the zone count at which the unit follows a live
    /// source, such as a screen, with no visible lag. `None` where the file
    /// records none, or records a value that is not a count above zero.
    #[must_use]
    pub fn reactive_zones(&self) -> Option<u32> {
        self.extra
            .get(REACTIVE_ZONES)
            .and_then(serde_json::Value::as_u64)
            .and_then(|zones| u32::try_from(zones).ok())
            .filter(|zones| *zones > 0)
    }
}

#[cfg(test)]
mod tests;
