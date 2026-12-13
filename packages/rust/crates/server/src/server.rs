//! `server.json`.

use std::io;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store::{Checked, JsonStore};
use crate::{access, compat, remote, studio};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Server {
    pub(crate) version: String,
    pub(crate) settings: ServerSettings,
}

impl Default for Server {
    fn default() -> Self {
        Self {
            version: compat::SERVER.to_owned(),
            settings: ServerSettings::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
// Each bool is one switch of `server.json`.
#[allow(clippy::struct_excessive_bools)]
pub(crate) struct ServerSettings {
    /// The server opens its network listener at start.
    pub(crate) share: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) work_folder: Option<std::path::PathBuf>,
    /// No route answers the password, and a backup holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) wifi: Option<Wifi>,
    /// The server installs each new catalog release: `catalog.rs`.
    #[serde(skip_serializing_if = "is_on")]
    pub(crate) catalog_updates: bool,
    #[serde(skip_serializing_if = "remote::Settings::is_empty")]
    pub(crate) remote: remote::Settings,
    /// The length of a transition of `POST /api/apply`, in milliseconds. 0
    /// sends each change at once.
    #[serde(skip_serializing_if = "crate::store::is_default")]
    pub(crate) transition_ms: u16,
    /// Autopilot runs programs. Off by default.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub(crate) autopilot: bool,
    /// The server sends anonymous statistics: `stats/mod.rs`.
    #[serde(skip_serializing_if = "is_on")]
    pub(crate) stats: bool,
    /// The access code that a client on the network gives: `access.rs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) access: Option<access::Code>,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            share: false,
            work_folder: None,
            wifi: None,
            catalog_updates: true,
            remote: remote::Settings::default(),
            transition_ms: 0,
            autopilot: false,
            stats: true,
            access: None,
        }
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "the signature of `skip_serializing_if`"
)]
fn is_on(value: &bool) -> bool {
    *value
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wifi {
    pub(crate) network: String,
    pub(crate) password: String,
}

impl Server {
    pub(crate) fn from_value(value: Value) -> Result<Self, String> {
        let writer = value
            .get("version")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let mut server: Self = serde_json::from_value(value).map_err(|e| {
            match writer
                .as_deref()
                .filter(|writer| compat::newer_server(writer))
            {
                Some(writer) => compat::refusal(studio::VERSION, Some(writer)),
                None => format!("the server settings are not valid: {e}"),
            }
        })?;
        compat::SERVER.clone_into(&mut server.version);
        remote::check(&server.settings.remote)?;
        Ok(server)
    }
}

impl Checked for Server {
    fn checked(self) -> Result<Self, String> {
        remote::check(&self.settings.remote)?;
        if self.settings.transition_ms > crate::fade::MAX_MS {
            return Err(format!(
                "`transition_ms` is above {} ms",
                crate::fade::MAX_MS
            ));
        }
        Ok(self)
    }

    fn private(&self) -> bool {
        self.settings.wifi.is_some() || self.settings.remote.key.is_some()
    }

    fn parse(text: &str) -> Result<Self, String> {
        Self::from_value(serde_json::from_str(text).map_err(|e| e.to_string())?)
    }
}

pub(crate) type Store = JsonStore<Server>;

/// Moves the `server` part of a `studio.json` from server 0.3.0 or earlier.
/// A `server.json` that exists wins.
pub(crate) fn migrate(
    studio: &studio::Store,
    server: &Store,
    path: Option<&Path>,
) -> io::Result<()> {
    let Some(mut old) = studio.get().server.clone() else {
        return Ok(());
    };
    compat::SERVER.clone_into(&mut old.version);
    if path.is_none_or(|path| !path.exists()) {
        server.set(Some(old), false)?;
    }
    studio.update(|studio| studio.server = None).map(drop)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use serde_json::json;

    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("govee-server-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_server_part_of_studio_json_moves_to_server_json() {
        let dir = dir("migrate");
        let old = json!({
            "server": { "version": "0.3.0", "settings": { "share": true, "wifi": { "network": "home", "password": "secret" } } },
            "studio": { "version": "0.1.0", "settings": { "theme": "light" } },
        });
        std::fs::write(dir.join("studio.json"), old.to_string()).unwrap();
        let studio = studio::Store::open(Some(dir.join("studio.json"))).unwrap();
        let server = Store::open(Some(dir.join("server.json"))).unwrap();
        migrate(&studio, &server, Some(&dir.join("server.json"))).unwrap();
        assert!(server.get().settings.share);
        assert_eq!(server.get().settings.wifi.as_ref().unwrap().network, "home");
        let written = std::fs::read_to_string(dir.join("studio.json")).unwrap();
        assert!(
            !written.contains("secret") && !written.contains("\"server\""),
            "{written}"
        );
        assert!(written.contains("light"), "{written}");
        let again = Store::open(Some(dir.join("server.json"))).unwrap();
        assert_eq!(*again.get(), *server.get());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_server_json_that_exists_wins_over_the_old_part() {
        let dir = dir("kept");
        let old = json!({ "server": { "version": "0.3.0", "settings": { "share": true } } });
        std::fs::write(dir.join("studio.json"), old.to_string()).unwrap();
        std::fs::write(
            dir.join("server.json"),
            json!({ "settings": { "share": false } }).to_string(),
        )
        .unwrap();
        let studio = studio::Store::open(Some(dir.join("studio.json"))).unwrap();
        let server = Store::open(Some(dir.join("server.json"))).unwrap();
        migrate(&studio, &server, Some(&dir.join("server.json"))).unwrap();
        assert!(!server.get().settings.share);
        assert!(studio.get().server.is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn an_unknown_key_from_a_newer_server_says_to_update() {
        let value = json!({ "version": "99.0.0", "settings": { "dmx": true } });
        let error = Server::from_value(value).unwrap_err();
        assert!(error.contains("Update govee-server"), "{error}");
    }
}
