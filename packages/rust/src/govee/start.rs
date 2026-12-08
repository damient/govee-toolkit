//! Start the facade: build the transports, apply the configuration, and let the
//! user's own device files replace what the build ships.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

use tokio::sync::broadcast;

use crate::codec::{Catalog, Mode};
use crate::config::Config;
use crate::error::{Error, Result};
use crate::govee::events::{Forwarder, forward};
use crate::govee::{Govee, Inner};
use crate::transport::Transport;
use crate::{installed, paths};

impl Govee {
    /// Start with the catalog of [`installed::load`], plus the user's own
    /// device files if the configuration opts into them.
    ///
    /// # Errors
    ///
    /// [`Error::Codec`] if a device file does not parse,
    /// [`Error::LocalDevices`] if the local directory cannot be read,
    /// [`Error::Configuration`] if the configuration cannot be applied, or
    /// [`Error::Transport`] if a transport cannot be started.
    pub async fn start(config: Config) -> Result<Self> {
        let installed = installed::load()?;
        if let Some(reason) = &installed.refused {
            tracing::warn!(%reason, "the cached catalog bundle was set aside");
        }
        let mut catalog = installed.catalog;
        if config.catalog.local_devices {
            overlay_local_devices(&mut catalog, &config)?;
        }
        let govee = Self::start_with(config, catalog).await?;
        let _ = govee.inner.music.set(Arc::new(installed.music));
        Ok(govee)
    }

    /// [`Govee::start`], with the configuration file for a `None` `config` and
    /// the catalog of [`Govee::start`] for a `None` `catalog`.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] if the configuration file cannot be read, and as for
    /// [`Govee::start`].
    pub async fn start_or_defaults(
        config: Option<Config>,
        catalog: Option<Catalog>,
    ) -> Result<Self> {
        let config = match config {
            Some(config) => config,
            None => Config::load()?,
        };
        match catalog {
            Some(catalog) => Self::start_with(config, catalog).await,
            None => Self::start(config).await,
        }
    }

    /// Start with a catalog the caller built.
    ///
    /// The SDK starts every transport this build carries, whether or not a
    /// device enables it: the modes a device may use are per-device settings,
    /// and starting one costs a socket at most — `ble` claims its adapter only
    /// when something needs it.
    ///
    /// # Errors
    ///
    /// See [`Govee::start`].
    #[cfg_attr(
        not(feature = "lan"),
        allow(
            clippy::unused_async,
            clippy::unused_async_trait_impl,
            clippy::vec_init_then_push,
            reason = "`lan` is the one transport that starts with an `await`"
        )
    )]
    pub async fn start_with(config: Config, catalog: Catalog) -> Result<Self> {
        let mut transports: Vec<Arc<dyn Transport>> = Vec::new();

        #[cfg(feature = "lan")]
        transports.push(Arc::new(
            crate::lan::Transport::start(config.lan.transport_options()?).await?,
        ));

        #[cfg(feature = "ble")]
        transports.push(Arc::new(crate::ble::Transport::start(
            crate::ble::Options::default(),
            &catalog,
        )?));

        // No key is not an error: `cloud` is opt-in, so the mode is reported
        // as unavailable, the same as one this build has no transport for.
        #[cfg(feature = "cloud")]
        if let Some(options) = config.cloud.transport_options(&config.env)? {
            transports.push(Arc::new(crate::cloud::Transport::start(options)?));
        } else {
            tracing::info!(
                "`cloud` carries no API key: set {}, put it in `.env`, or set `cloud.key_file`",
                crate::config::KEY_ENV
            );
        }

        Self::attach(config, catalog, transports)
    }

    /// Use transports the caller already built.
    ///
    /// The entry point for anything that must bind its own sockets or hold its
    /// own adapter: a test against the simulator, or a host that embeds the SDK
    /// beside other traffic.
    ///
    /// # Errors
    ///
    /// [`Error::Configuration`] if the configuration cannot be applied, or if
    /// two transports claim the same mode — one of them would never be
    /// reached, and a silent drop lets something the caller did not build serve
    /// a command.
    pub fn attach<I>(config: Config, catalog: Catalog, transports: I) -> Result<Self>
    where
        I: IntoIterator<Item = Arc<dyn Transport>>,
    {
        let problems = config.problems();
        if !problems.is_empty() {
            return Err(Error::Configuration(problems));
        }

        let mut by_mode: BTreeMap<Mode, Arc<dyn Transport>> = BTreeMap::new();
        for transport in transports {
            let mode = transport.mode();
            if by_mode.insert(mode, transport).is_some() {
                return Err(Error::Configuration(vec![crate::config::Problem {
                    device: None,
                    message: format!("two transports were attached for `{mode}`"),
                }]));
            }
        }

        let (events, _) = broadcast::channel(256);
        let inner = Arc::new(Inner {
            catalog,
            config,
            transports: by_mode,
            events: events.clone(),
            status_requests: Mutex::new(HashMap::new()),
            streams: crate::govee::ArmedStreams::default(),
            settling: crate::govee::settle::Settling::default(),
            scanned: tokio::sync::Mutex::default(),
            heard: Mutex::default(),
            music: std::sync::OnceLock::new(),
        });

        let forwarder = Forwarder(
            inner
                .transports
                .values()
                .map(|transport| {
                    tokio::spawn(forward(
                        Arc::clone(&inner),
                        transport.events(),
                        events.clone(),
                    ))
                })
                .collect(),
        );

        let govee = Self {
            inner,
            _forwarder: Arc::new(forwarder),
        };

        // The caches already hold devices: check them against the device files
        // now, rather than after a scan.
        let problems = govee.check_devices();
        for problem in &problems {
            tracing::warn!(%problem, "configuration");
        }
        Ok(govee)
    }

    /// A facade with `config` that shares the catalog, the transports and the
    /// known devices of this one. No socket is bound and no scan runs.
    ///
    /// # Errors
    ///
    /// [`Error::Configuration`] as for [`Govee::attach`], and when `config`
    /// changes `catalog`, `lan`, `cloud` or the API key.
    pub fn reconfigure(&self, config: Config) -> Result<Self> {
        let old = self.config();
        let started = same(&old.catalog, &config.catalog)
            && same(&old.lan, &config.lan)
            && same(&old.cloud, &config.cloud)
            && old.cloud.key(&old.env)? == config.cloud.key(&config.env)?;
        if !started {
            return Err(Error::Configuration(vec![crate::config::Problem {
                device: None,
                message: "the change needs a new start: it changes `catalog`, `lan`, `cloud` or \
                          the API key"
                    .to_owned(),
            }]));
        }
        let transports = self.inner.transports.values().cloned().collect::<Vec<_>>();
        let govee = Self::attach(config, self.inner.catalog.clone(), transports)?;
        if let Some(music) = self.inner.music.get() {
            let _ = govee.inner.music.set(Arc::clone(music));
        }
        if let (Ok(old), Ok(mut new)) = (self.inner.heard.lock(), govee.inner.heard.lock()) {
            new.clone_from(&old);
        }
        if let (Ok(old), Ok(mut new)) = (
            self.inner.scanned.try_lock(),
            govee.inner.scanned.try_lock(),
        ) {
            new.clone_from(&old);
        }
        Ok(govee)
    }
}

/// The parts carry no `PartialEq`. A part that does not serialize is a change.
fn same<T: serde::Serialize>(a: &T, b: &T) -> bool {
    match (serde_json::to_value(a), serde_json::to_value(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Let the user's own device files replace what the build ships.
fn overlay_local_devices(catalog: &mut Catalog, config: &Config) -> Result<()> {
    let directory = config
        .catalog
        .directory
        .clone()
        .unwrap_or_else(paths::local_devices_dir);

    let entries = match std::fs::read_dir(&directory) {
        Ok(entries) => entries,
        // An opt-in before any file exists is not an error.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => {
            return Err(Error::LocalDevices {
                path: directory.display().to_string(),
                reason: e.to_string(),
            });
        }
    };

    let mut files: Vec<(String, String)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "yaml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).map_err(|e| Error::LocalDevices {
            path: path.display().to_string(),
            reason: e.to_string(),
        })?;
        files.push((path.display().to_string(), text));
    }
    files.sort();

    let replaced = catalog.overlay(files.iter().map(|(f, y)| (f.as_str(), y.as_str())))?;
    for overridden in replaced {
        tracing::warn!(
            sku = %overridden.sku,
            was = %overridden.was,
            now = %overridden.now,
            "a local device file replaced the one shipped with this build"
        );
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::transport::DeviceId;

    fn config(text: &str) -> Config {
        serde_norway::from_str(text).unwrap()
    }

    #[tokio::test]
    async fn reconfigure_keeps_the_transports_and_takes_the_devices() {
        let catalog = Catalog::embedded().unwrap();
        let govee = Govee::attach(Config::default(), catalog, Vec::new()).unwrap();
        let named = govee
            .reconfigure(config("devices:\n  AA:BB:\n    name: desk\n"))
            .unwrap();
        assert_eq!(
            named.config().name_for(&DeviceId::new("aa:bb")),
            Some("desk")
        );
        assert_eq!(govee.config().name_for(&DeviceId::new("aa:bb")), None);
    }

    #[tokio::test]
    async fn reconfigure_refuses_a_change_to_a_transport() {
        let catalog = Catalog::embedded().unwrap();
        let govee = Govee::attach(Config::default(), catalog, Vec::new()).unwrap();
        let slower = config("lan:\n  status_timeout_ms: 1234\n");
        assert!(matches!(
            govee.reconfigure(slower),
            Err(Error::Configuration(_))
        ));
    }
}
