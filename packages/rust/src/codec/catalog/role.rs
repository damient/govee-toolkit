use std::fmt;

use serde::{Deserialize, Serialize};

/// What a command is for. `devices/schema.yaml` lists the arguments of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Reports the state. Fire-and-verify sends it after a command.
    Status,
    /// Turns the device on and off.
    Power,
    /// Sets the brightness.
    Brightness,
    /// Sets one color over the whole device.
    Color,
    /// Sets the white temperature.
    ColorTemp,
    /// Arms and disarms the raw segment channel.
    SegmentEnable,
    /// Paints every zone at once.
    SegmentColor,
    /// Paints one color over the zones that a mask names.
    SegmentColorMasked,
    /// Paints every LED and stores it. It stays after the sender stops.
    Draw,
    /// Sets zone interpolation in a frame of its own.
    SegmentGradient,
    /// Wakes the Wi-Fi module before provisioning, and releases it after.
    WifiLink,
    /// Reports the endpoint that the device asks provisioning for.
    WifiApiType,
    /// Carries the network credentials.
    WifiProvision,
    /// The credentials and the endpoint that [`Role::WifiApiType`] reports.
    WifiProvisionWithApi,
    /// Reads the Wi-Fi MAC over `ble`.
    WifiMac,
    /// Reports whether the device joined the network after provisioning.
    WifiJoined,
    /// Turns LAN Control on and off.
    LanControl,
    /// Reports whether LAN Control is on.
    LanControlState,
    /// Plays an effect that the device renders from its own microphone.
    Music,
    /// Uploads the parameters of a scene, then plays it.
    Scene,
    /// Plays a scene that the firmware stores, by its code alone.
    SceneBuiltin,
    /// Stores the colors and the parameters of a music effect, then plays it.
    MusicTransfer,
}

impl Role {
    /// Every role. `Display` gives the name that a device file writes.
    pub const CLAIMABLE: [Self; 22] = [
        Self::Status,
        Self::Power,
        Self::Brightness,
        Self::Color,
        Self::ColorTemp,
        Self::SegmentEnable,
        Self::SegmentColor,
        Self::SegmentColorMasked,
        Self::Draw,
        Self::SegmentGradient,
        Self::WifiLink,
        Self::WifiApiType,
        Self::WifiProvision,
        Self::WifiProvisionWithApi,
        Self::WifiMac,
        Self::WifiJoined,
        Self::LanControl,
        Self::LanControlState,
        Self::Music,
        Self::Scene,
        Self::SceneBuiltin,
        Self::MusicTransfer,
    ];
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Status => "status",
            Self::Power => "power",
            Self::Brightness => "brightness",
            Self::Color => "color",
            Self::ColorTemp => "color_temp",
            Self::SegmentEnable => "segment_enable",
            Self::SegmentColor => "segment_color",
            Self::SegmentColorMasked => "segment_color_masked",
            Self::Draw => "draw",
            Self::SegmentGradient => "segment_gradient",
            Self::WifiLink => "wifi_link",
            Self::WifiApiType => "wifi_api_type",
            Self::WifiProvision => "wifi_provision",
            Self::WifiProvisionWithApi => "wifi_provision_with_api",
            Self::WifiMac => "wifi_mac",
            Self::WifiJoined => "wifi_joined",
            Self::LanControl => "lan_control",
            Self::LanControlState => "lan_control_state",
            Self::Music => "music",
            Self::Scene => "scene",
            Self::SceneBuiltin => "scene_builtin",
            Self::MusicTransfer => "music_transfer",
        })
    }
}
