//! The part of `server.json` that remote access keeps, and its checks.

use serde::{Deserialize, Serialize};

use crate::work::is_id;

/// The relay that a server with no `relay` setting opens.
pub(crate) const RELAY: &str = "wss://lv.gvetk.com/v1/studio";

const ACTIONS: usize = 64;
/// One day, in minutes.
const PAUSE_MAX: u32 = 1440;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    pub(crate) enabled: bool,
    /// One timed action at a time across all the actions, on top of the
    /// `single` of each action.
    #[serde(skip_serializing_if = "is_true")]
    pub(crate) single: bool,
    /// The minutes from the start of a run of any action to the next start
    /// of any action, on top of the `pause` of each action.
    #[serde(skip_serializing_if = "is_zero")]
    pub(crate) pause: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) studio_id: Option<String>,
    /// No route answers it, and a backup holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) key: Option<String>,
    /// `None` is [`RELAY`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) relay: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) actions: Vec<Action>,
    /// The relay welcomed this studio ID and key once. A change of either,
    /// or a refusal of the relay, clears it.
    #[serde(skip_serializing_if = "is_false")]
    pub(crate) verified: bool,
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the signature of `skip_serializing_if`"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the signature of `skip_serializing_if`"
)]
const fn is_true(value: &bool) -> bool {
    *value
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the signature of `skip_serializing_if`"
)]
const fn is_zero(value: &u32) -> bool {
    *value == 0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            single: true,
            pause: 0,
            studio_id: None,
            key: None,
            relay: None,
            actions: Vec::new(),
            verified: false,
        }
    }
}

impl Settings {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub(crate) fn relay(&self) -> &str {
        self.relay.as_deref().unwrap_or(RELAY)
    }

    /// The identifier and the key, when the link can open.
    pub(crate) fn credentials(&self) -> Option<(&str, &str)> {
        Some((self.studio_id.as_deref()?, self.key.as_deref()?))
    }

    pub(crate) fn action(&self, id: &str) -> Option<&Action> {
        self.actions.iter().find(|action| action.id == id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Action {
    /// A v4 UUID. The server gives it: a web page sends it to run the action.
    #[serde(default)]
    pub(crate) id: String,
    pub(crate) run: Kind,
    /// A timed action refuses a run while the last one plays.
    #[serde(default = "single")]
    pub(crate) single: bool,
    /// Minutes from the start of a run to the next run.
    #[serde(default)]
    pub(crate) pause: u32,
}

const fn single() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Kind {
    BasicScene {
        scene: String,
    },
    /// `track: None` is a scene of `scenes/` with no track.
    StageScene {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track: Option<String>,
        scene: String,
    },
    /// On the player of `room`, or of the default output.
    Track {
        track: String,
        #[serde(default)]
        repeat: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room: Option<String>,
    },
    /// Stops every player, or the player of `room`.
    Stop {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room: Option<String>,
    },
    /// Pauses every show that plays, or the show of the player of `room`.
    /// Fails with `idle` when no show plays there.
    Pause {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room: Option<String>,
    },
    /// Every light that answers, or the lights of `room`.
    Power {
        on: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room: Option<String>,
    },
    /// Every light that answers, or the lights of `room`. Percent.
    Brightness {
        level: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        room: Option<String>,
    },
}

impl Kind {
    /// The room that the action names. `None` for every room.
    pub(crate) fn room(&self) -> Option<&str> {
        match self {
            Self::Track { room, .. }
            | Self::Stop { room }
            | Self::Pause { room }
            | Self::Power { room, .. }
            | Self::Brightness { room, .. } => room.as_deref(),
            Self::BasicScene { .. } | Self::StageScene { .. } => None,
        }
    }
}

impl Action {
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.pause > PAUSE_MAX {
            return Err(format!("`pause` takes 0 to {PAUSE_MAX} minutes"));
        }
        match &self.run {
            Kind::BasicScene { scene } if !is_id(scene) => {
                Err(format!("`{scene}` is not a scene id"))
            }
            Kind::StageScene { track, scene } => {
                if track.as_deref().is_some_and(|track| !is_id(track)) || !is_id(scene) {
                    return Err("the track or the scene is not a valid id".to_owned());
                }
                Ok(())
            }
            Kind::Track { track, .. } if !is_id(track) => {
                Err(format!("`{track}` is not a track id"))
            }
            Kind::Brightness { level, .. } if !(1..=100).contains(level) => {
                Err("`level` takes 1 to 100".to_owned())
            }
            kind => match kind.room() {
                Some(room) if !is_id(room) => Err(format!("`{room}` is not a room id")),
                _ => Ok(()),
            },
        }
    }
}

pub(crate) fn check_list(actions: &[Action]) -> Result<(), String> {
    if actions.len() > ACTIONS {
        return Err(format!("remote access holds {ACTIONS} actions at most"));
    }
    for (at, action) in actions.iter().enumerate() {
        if uuid::Uuid::try_parse(&action.id).is_err() {
            return Err(format!("`{}` is not a UUID", action.id));
        }
        if actions.iter().take(at).any(|kept| kept.id == action.id) {
            return Err(format!("`{}` names two actions", action.id));
        }
        action.check()?;
    }
    Ok(())
}

fn token(text: &str, prefix: &str, length: std::ops::RangeInclusive<usize>) -> bool {
    text.strip_prefix(prefix).is_some_and(|rest| {
        length.contains(&rest.len())
            && rest
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    })
}

/// `st_` and 16 to 64 lowercase letters or digits.
pub(crate) fn is_studio_id(text: &str) -> bool {
    token(text, "st_", 16..=64)
}

/// `sk_` and 32 to 128 lowercase letters or digits.
pub(crate) fn is_key(text: &str) -> bool {
    token(text, "sk_", 32..=128)
}

/// `wss://` on any host, `ws://` on a loopback host for a relay under test.
pub(crate) fn is_relay(text: &str) -> bool {
    let Ok(uri) = text.parse::<axum::http::Uri>() else {
        return false;
    };
    let host = uri.host().unwrap_or_default();
    match uri.scheme_str() {
        Some("wss") => !host.is_empty(),
        Some("ws") => matches!(host, "localhost" | "127.0.0.1" | "[::1]"),
        _ => false,
    }
}

pub(crate) fn check(settings: &Settings) -> Result<(), String> {
    if settings
        .studio_id
        .as_deref()
        .is_some_and(|id| !is_studio_id(id))
    {
        return Err("the studio id has the shape `st_` and 16 to 64 letters or digits".to_owned());
    }
    if settings.key.as_deref().is_some_and(|key| !is_key(key)) {
        return Err("the key has the shape `sk_` and 32 to 128 letters or digits".to_owned());
    }
    if settings
        .relay
        .as_deref()
        .is_some_and(|relay| !is_relay(relay))
    {
        return Err("the relay is a `wss://` address".to_owned());
    }
    if settings.pause > PAUSE_MAX {
        return Err(format!("`pause` takes 0 to {PAUSE_MAX} minutes"));
    }
    check_list(&settings.actions)
}
