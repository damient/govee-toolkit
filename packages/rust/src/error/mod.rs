//! Errors the facade can return.

use crate::codec::{ArgRole, Mode, Role};
use crate::config::Problem;
use crate::transport::DeviceId;

mod category;

pub use category::Category;

/// Why an enabled mode has no transport. `doctor` reports the same fact
/// before any command is sent, so the sentence lives here once.
pub(crate) const NO_TRANSPORT_IN_BUILD: &str =
    "is enabled but this build carries no transport for it; a transport is a cargo feature";

/// Anything that can go wrong between a call and the bytes on the wire.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Encoding failed: an unknown SKU, an unknown command, an argument out of
    /// range. Nothing was sent.
    #[error(transparent)]
    Codec(#[from] crate::codec::Error),

    /// The transport failed.
    #[error(transparent)]
    Transport(#[from] crate::transport::Error),

    /// A target names no device: it reads as two kinds, or it matches
    /// nothing the SDK knows.
    #[error(transparent)]
    Select(#[from] crate::select::Error),

    /// A scene could not be found, read or fetched. Nothing was sent.
    #[error(transparent)]
    Scenes(#[from] crate::scenes::Error),

    /// The configuration file could not be read or parsed.
    #[error("configuration `{path}`: {reason}")]
    Config {
        /// The file.
        path: String,
        /// What is wrong with it.
        reason: String,
    },

    /// The configuration enables something that cannot work. Reported at
    /// startup, not on the command that would have failed.
    #[error("the configuration cannot be applied:\n  {}", .0.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n  "))]
    Configuration(Vec<Problem>),

    /// Every enabled mode is refused right now. There is nothing beyond the
    /// modes listed here.
    #[error("{id}: none of the enabled modes is available ({})", .modes.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))]
    NoModeAvailable {
        /// The device.
        id: DeviceId,
        /// The modes that were tried, in preference order.
        modes: Vec<Mode>,
    },

    /// A caller asked for one mode, and the configuration does not enable it
    /// for this device. The caller never overrides what the user enabled.
    #[error(
        "{id}: mode `{mode}` is not enabled for this device; the configuration decides which modes a device has"
    )]
    ModeNotEnabled {
        /// The device.
        id: DeviceId,
        /// The mode the caller asked for.
        mode: Mode,
    },

    /// A mode the configuration enables has no transport in this build.
    #[error("{id}: mode `{mode}` {NO_TRANSPORT_IN_BUILD}")]
    ModeNotImplemented {
        /// The device.
        id: DeviceId,
        /// The mode.
        mode: Mode,
    },

    /// A mode the configuration enables needs a credential it does not carry,
    /// so this build started without that transport. Not
    /// [`Error::ModeNotImplemented`], which is a mode the build has no
    /// transport for at all.
    #[error("{id}: mode `{mode}` is enabled but carries no credential — {remedy}")]
    MissingCredential {
        /// The device.
        id: DeviceId,
        /// The mode.
        mode: Mode,
        /// What to set to supply it.
        remedy: &'static str,
    },

    /// The device file names no command for a role the SDK invokes on its own.
    ///
    /// Mark the right entry `role:` in `devices/<SKU>.yaml`. Fire-and-verify
    /// runs without a `status` entry; [`crate::DeviceHandle::status`] fails.
    #[error("{sku}: no command in `commands.{mode}` is marked `role: {role}`")]
    NoRoleCommand {
        /// The SKU whose file is missing it.
        sku: String,
        /// The mode that was asked for.
        mode: Mode,
        /// The role nothing claims.
        role: Role,
    },

    /// A command the SDK invokes on its own does not mark the argument the
    /// SDK has to fill. Mark it with an argument `role:`.
    #[error(
        "{sku}: `commands.{mode}.{command}` marks no argument `role: {arg_role}`, so there is nothing to put the value in"
    )]
    NoRoleArg {
        /// The SKU whose file is missing it.
        sku: String,
        /// The mode the command was taken from.
        mode: Mode,
        /// The device file entry.
        command: String,
        /// The argument role nothing claims.
        arg_role: ArgRole,
    },

    /// A stream was asked for a zone count nothing records.
    ///
    /// The count belongs to the physical unit, not to the SKU. Measure it
    /// (`docs/protocol/lan.md` 2.3) and record it, or ask for a count.
    #[error("{sku}: the zone count asked for is not recorded for this unit")]
    ZoneCountUnknown {
        /// The SKU whose file leaves it at zero.
        sku: String,
    },

    /// A frame carried a different number of colors than the stream streams.
    /// The firmware reads the count off the frame, so a change mid-stream
    /// re-groups the LEDs.
    #[error("this stream carries {expected} zones, not {got}")]
    ZoneCountMismatch {
        /// What the stream was opened with.
        expected: usize,
        /// What the caller supplied.
        got: usize,
    },

    /// A paint stated a different number of colors than the zone count it was
    /// asked for. One color fills every zone, and a list states them all.
    #[error("{sku}: this paints {expected} zones, not {got} colors")]
    ColorCountMismatch {
        /// The SKU asked for.
        sku: String,
        /// The zone count the paint resolved.
        expected: usize,
        /// How many colors the caller supplied.
        got: usize,
    },

    /// A paint named a zone list and more than one color. A frame that names
    /// the zones it paints carries one color for all of them.
    #[error("a zone list takes one color, not {colors}")]
    ZoneListColorCount {
        /// How many colors the caller supplied.
        colors: usize,
    },

    /// A zone count the unit renders no finer than a smaller one. The firmware
    /// groups the LEDs to serve the count, so the colors past that grouping
    /// reach no LED of their own.
    #[error(
        "{sku}: {zones} zones render as {rendered} on this unit; it refines at {changepoints:?}"
    )]
    ResolutionNotDistinct {
        /// The SKU asked for.
        sku: String,
        /// What the caller asked for.
        zones: usize,
        /// What the unit renders it as.
        rendered: u32,
        /// Every count at which this unit refines, from
        /// `measurements.resolution_changepoints`.
        changepoints: Vec<u32>,
    },

    /// A zone index past the last zone of the stream.
    #[error("zone {index} is past the last of this stream's {zones} zones")]
    ZoneOutOfRange {
        /// The zero-based index asked for.
        index: usize,
        /// What the stream carries.
        zones: usize,
    },

    /// A paint asked for native resolution over a mode that paints by
    /// zone mask. No per-pixel channel sits behind such a mode: ask for
    /// [`Resolution::App`](crate::stream::Resolution::App),
    /// [`Resolution::Groups`](crate::stream::Resolution::Groups) or an
    /// explicit count.
    #[error("{sku}: mode `{mode}` paints zones by mask and cannot reach native resolution")]
    NativeZonesUnreachable {
        /// The SKU asked for.
        sku: String,
        /// The mode asked for.
        mode: Mode,
    },

    /// A caller stated more zones than the mode paints. The firmware drops
    /// what is past the last zone in silence, so such a frame would look sent
    /// and paint nothing.
    #[error("{sku}: {zones} zones asked for, and mode `{mode}` paints {limit} at most")]
    ZoneCountUnsupported {
        /// The SKU asked for.
        sku: String,
        /// The mode the stream was opened on.
        mode: Mode,
        /// What the caller asked for.
        zones: usize,
        /// What the device file declares the mode paints.
        limit: usize,
    },

    /// A paint over a mode whose device file bounds its zone mask by
    /// nothing.
    ///
    /// The bound is the `count:` on the argument marked `role: zones`, or the
    /// width of the mask field. A dropped mask looks exactly like an applied
    /// one, so a file that declares neither cannot paint.
    #[error("{sku}: mode `{mode}`, command `{command}` bounds its zone mask by nothing")]
    ZoneMaskUnbounded {
        /// The SKU asked for.
        sku: String,
        /// The mode asked for.
        mode: Mode,
        /// The device file entry that paints by mask.
        command: String,
    },

    /// A stream was asked for a rate at or below zero. Out of range, not
    /// clamped: the nearest legal value would flood the channel.
    #[error("a stream rate must be above zero, not {hz}")]
    StreamRateOutOfRange {
        /// What the caller asked for, in hertz.
        hz: f64,
    },

    /// A `.env` file could not be read or does not parse.
    #[error("environment file `{path}`: {reason}")]
    Env {
        /// The file.
        path: String,
        /// What is wrong with it.
        reason: String,
    },

    /// A device refused a provisioning transfer. The device holds the network
    /// it had, and the credentials it was sent are gone.
    #[error("{id}: the device refused the credentials, with status {status}")]
    ProvisionRefused {
        /// The device that answered.
        id: DeviceId,
        /// The status its acknowledgement carried. `0` is the only value that
        /// accepts, so this is never `0`.
        status: i64,
    },

    /// A device file could not be read from the user's own directory.
    #[error("local device file `{path}`: {reason}")]
    LocalDevices {
        /// The file or directory.
        path: String,
        /// What went wrong.
        reason: String,
    },

    /// A catalog bundle was refused: its signature, its version or its files.
    /// The catalog in use does not change.
    #[error("catalog bundle: {reason}")]
    CatalogBundle {
        /// What went wrong.
        reason: String,
    },
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// A stable, language-neutral identifier for this failure. One namespace
    /// with [`crate::codec::Error::code`] and
    /// [`crate::transport::Error::code`].
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Codec(e) => e.code(),
            Self::Transport(e) => e.code(),
            Self::Select(e) => e.code(),
            Self::Scenes(e) => e.code(),
            Self::Config { .. } => "config",
            Self::Configuration(_) => "configuration",
            Self::NoModeAvailable { .. } => "no_mode_available",
            Self::ModeNotEnabled { .. } => "mode_not_enabled",
            Self::ModeNotImplemented { .. } => "mode_not_implemented",
            Self::MissingCredential { .. } => "missing_credential",
            Self::NoRoleCommand { role, .. } => match role {
                Role::Status => "no_status_command",
                Role::Power
                | Role::Brightness
                | Role::Color
                | Role::ColorTemp
                | Role::Music
                | Role::Scene
                | Role::SceneBuiltin
                | Role::MusicTransfer => "no_verb_command",
                Role::SegmentEnable
                | Role::SegmentColor
                | Role::SegmentColorMasked
                | Role::Draw
                | Role::SegmentGradient => "no_segment_command",
                Role::WifiLink
                | Role::WifiApiType
                | Role::WifiProvision
                | Role::WifiProvisionWithApi
                | Role::WifiMac
                | Role::WifiJoined
                | Role::LanControl
                | Role::LanControlState => "no_provisioning_command",
            },
            Self::NoRoleArg { .. } => "no_role_arg",
            Self::ZoneCountUnknown { .. } => "zone_count_unknown",
            Self::ZoneCountMismatch { .. } => "zone_count_mismatch",
            Self::ColorCountMismatch { .. } => "color_count_mismatch",
            Self::ZoneListColorCount { .. } => "zone_list_color_count",
            Self::ResolutionNotDistinct { .. } => "resolution_not_distinct",
            Self::ZoneOutOfRange { .. } => "zone_out_of_range",
            Self::NativeZonesUnreachable { .. } => "native_zones_unreachable",
            Self::ZoneCountUnsupported { .. } => "zone_count_unsupported",
            Self::ZoneMaskUnbounded { .. } => "zone_mask_unbounded",
            Self::StreamRateOutOfRange { .. } => "stream_rate_out_of_range",
            Self::Env { .. } => "env",
            Self::ProvisionRefused { .. } => "provision_refused",
            Self::LocalDevices { .. } => "local_devices",
            Self::CatalogBundle { .. } => "catalog_bundle",
        }
    }

    /// The device does not answer now: no mode reaches it, nothing knows it,
    /// the system finds no route to it, or it goes silent while its `ble` link
    /// opens. A later call can succeed. [`Error::code`] keeps `io` for the last
    /// two cases, and the message keeps the cause.
    #[must_use]
    pub fn is_offline(&self) -> bool {
        matches!(self, Self::Transport(error) if error.no_host())
            || matches!(
                self.code(),
                "no_mode_available" | "mode_unavailable" | "unreachable" | "unknown_device"
            )
    }

    /// The family this failure belongs to.
    #[must_use]
    pub fn category(&self) -> Category {
        match self {
            Self::Scenes(e) => e.category(),
            Self::Codec(_)
            | Self::NoRoleCommand { .. }
            | Self::NoRoleArg { .. }
            | Self::ZoneCountUnknown { .. }
            | Self::ZoneCountMismatch { .. }
            | Self::ColorCountMismatch { .. }
            | Self::ZoneListColorCount { .. }
            | Self::ResolutionNotDistinct { .. }
            | Self::ZoneOutOfRange { .. }
            | Self::NativeZonesUnreachable { .. }
            | Self::ZoneCountUnsupported { .. }
            | Self::ZoneMaskUnbounded { .. }
            | Self::StreamRateOutOfRange { .. } => Category::Codec,
            Self::Transport(_) | Self::NoModeAvailable { .. } | Self::ProvisionRefused { .. } => {
                Category::Transport
            }
            Self::Config { .. }
            | Self::Select(_)
            | Self::Configuration(_)
            | Self::ModeNotEnabled { .. }
            | Self::ModeNotImplemented { .. }
            | Self::MissingCredential { .. }
            | Self::Env { .. }
            | Self::LocalDevices { .. }
            | Self::CatalogBundle { .. } => Category::Config,
        }
    }
}
