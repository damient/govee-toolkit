//! The arguments that each role marks. See `devices/schema.yaml`.

use crate::codec::catalog::{ArgRole, ArgSpec, Command, Role};

/// What a `role: color` entry must mark. The wire carries the triple packed or
/// spread, and the file marks the three components either way.
const COLOR_COMPONENTS: [ArgRole; 3] = [ArgRole::Red, ArgRole::Green, ArgRole::Blue];

/// The RGB rendering of a temperature, on a `role: color_temp` entry. The
/// frame carries all three or none: a rendering missing one channel is a color
/// nobody asked for.
const WHITE_COMPONENTS: [ArgRole; 3] = [ArgRole::WhiteRed, ArgRole::WhiteGreen, ArgRole::WhiteBlue];

/// The color a `role: music` entry imposes, if it imposes one. The four come
/// together: a triple with no switch is a color the firmware never plays, and
/// a switch with no triple selects one the frame does not carry.
const IMPOSED_COLOR: [ArgRole; 4] = [
    ArgRole::ColorMode,
    ArgRole::Red,
    ArgRole::Green,
    ArgRole::Blue,
];

/// What a `role: music_transfer` entry must mark. `role: sensitivity` is
/// optional.
const MUSIC_TRANSFER: [ArgRole; 4] = [
    ArgRole::Effect,
    ArgRole::Colors,
    ArgRole::ColorCount,
    ArgRole::EffectParams,
];

/// What every provisioning entry must mark, whatever its frames look like.
const WIFI_CREDENTIALS: [ArgRole; 6] = [
    ArgRole::Network,
    ArgRole::Password,
    ArgRole::RunMode,
    ArgRole::TimezoneHours,
    ArgRole::TimezoneMinutes,
    ArgRole::IotVersion,
];

const WIFI_CREDENTIALS_WITH_API: [ArgRole; 7] = [
    ArgRole::Network,
    ArgRole::Password,
    ArgRole::RunMode,
    ArgRole::TimezoneHours,
    ArgRole::TimezoneMinutes,
    ArgRole::IotVersion,
    ArgRole::ApiUrl,
];

/// A role the SDK invokes on its own fills some of its arguments. The SDK knows
/// no argument name, so the file must mark which ones. See
/// `devices/schema.yaml`.
pub(super) fn check_role_args(role: Role, command: &Command) -> Vec<String> {
    let required: &[ArgRole] = match role {
        Role::Power => &[ArgRole::On],
        Role::Brightness => &[ArgRole::Brightness],
        Role::Color => &COLOR_COMPONENTS,
        Role::ColorTemp => &[ArgRole::ColorTemp],
        Role::SegmentEnable | Role::WifiLink | Role::LanControl | Role::LanControlState => {
            &[ArgRole::Enable]
        }
        Role::SegmentColor => &[ArgRole::Colors],
        Role::SegmentColorMasked | Role::Draw => &[ArgRole::Colors, ArgRole::Zones],
        Role::SegmentGradient => &[ArgRole::Gradient],
        Role::WifiApiType => &[ArgRole::ApiType],
        Role::WifiProvision => &WIFI_CREDENTIALS,
        Role::WifiProvisionWithApi => &WIFI_CREDENTIALS_WITH_API,
        Role::WifiMac => &[ArgRole::Mac],
        Role::WifiJoined => &[ArgRole::JoinStatus],
        Role::Status => &[],
        Role::Music => &[ArgRole::Effect],
        Role::Scene => &[ArgRole::SceneCode, ArgRole::SceneParam, ArgRole::SceneType],
        Role::SceneBuiltin => &[ArgRole::SceneCode],
        Role::MusicTransfer => &MUSIC_TRANSFER,
    };
    let mut problems: Vec<String> = required
        .iter()
        .filter(|arg_role| command.arg_for(**arg_role).is_none())
        .map(|arg_role| {
            format!("`role: {role}` must declare an argument marked `role: {arg_role}`")
        })
        .collect();
    if role == Role::ColorTemp {
        problems.extend(all_or_none(
            command,
            &WHITE_COMPONENTS,
            "the white rendering",
        ));
    }
    if role == Role::Music {
        problems.extend(all_or_none(command, &IMPOSED_COLOR, "the imposed color"));
    }
    if role == Role::WifiMac
        && let Some(spec) = command
            .arg_for(ArgRole::Mac)
            .and_then(|arg| command.args.get(arg))
        && !matches!(
            spec,
            ArgSpec::Bytes {
                max_len: Some(6),
                ..
            }
        )
    {
        problems.push("the argument marked `role: mac` must declare `max_len: 6`".to_owned());
    }
    problems
}

/// The arguments of `group` come together or not at all.
///
/// `what` names the group in the message, as the reader of the device file
/// would name it.
fn all_or_none(command: &Command, group: &[ArgRole], what: &str) -> Vec<String> {
    let declared = group
        .iter()
        .filter(|arg_role| command.arg_for(**arg_role).is_some())
        .count();
    if declared == 0 || declared == group.len() {
        return Vec::new();
    }
    group
        .iter()
        .filter(|arg_role| command.arg_for(**arg_role).is_none())
        .map(|arg_role| {
            format!("declares part of {what} but no argument marked `role: {arg_role}`")
        })
        .collect()
}
