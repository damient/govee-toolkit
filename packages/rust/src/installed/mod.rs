//! The catalog that a program starts with: the embedded catalog, or the signed
//! bundle in [`paths::catalog_dir`] when that bundle is newer.
//! `docs/catalog-updates.md`.
//!
//! The signature is checked again at each load. A cached bundle that fails
//! the check leaves the embedded catalog in use, and [`Installed::refused`]
//! says why.

use std::path::{Path, PathBuf};

use crate::codec::music::Music;
use crate::codec::{CATALOG_VERSION, Catalog};
use crate::error::Result;
use crate::paths;

mod bundle;
#[cfg(feature = "catalog-update")]
mod fetch;
mod report;
mod select;

use bundle::refused;
pub use bundle::{BUNDLE_FORMAT, Bundle, Opened, PUBLIC_KEY};
#[cfg(feature = "catalog-update")]
pub use fetch::{LATEST, fetch, update};
pub use select::Held;

/// The file name of the bundle, in the cache and on a release.
pub const BUNDLE_FILE: &str = "catalog-bundle.json";
/// The file name of its signature.
pub const SIGNATURE_FILE: &str = "catalog-bundle.json.minisig";

/// Where the catalog in use comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// The catalog compiled into this build, at [`CATALOG_VERSION`].
    Embedded,
    /// A signed bundle in the cache, at this version.
    Bundle(String),
}

/// The catalog and the music effects in use.
#[derive(Debug, Clone)]
pub struct Installed {
    /// The device catalog.
    pub catalog: Catalog,
    /// The music effects.
    pub music: Music,
    /// Where both come from.
    pub source: Source,
    /// Why the cached bundle was set aside, if it was.
    pub refused: Option<String>,
    /// The files of the bundle that need a later build.
    pub held: Vec<Held>,
}

impl Installed {
    /// The catalog version in use. `None` for a build with no version.
    #[must_use]
    pub fn version(&self) -> Option<&str> {
        match &self.source {
            Source::Embedded => CATALOG_VERSION,
            Source::Bundle(version) => Some(version),
        }
    }
}

/// What [`install`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The bundle is in the cache, and the next start uses it.
    Installed(String),
    /// The catalog in use is this version or later. Nothing was written.
    Current(String),
}

/// The catalog to start with.
///
/// # Errors
///
/// [`crate::Error::Codec`] if the embedded catalog does not load. A cached
/// bundle never fails the load: see [`Installed::refused`].
pub fn load() -> Result<Installed> {
    load_from(&paths::catalog_dir())
}

/// [`load`], with the bundle read from `dir`.
///
/// # Errors
///
/// As [`load`].
pub fn load_from(dir: &Path) -> Result<Installed> {
    let mut refused = None;
    match cached(dir).and_then(|bundle| {
        bundle
            .filter(Bundle::is_newer)
            .map(|bundle| bundle.open().map(|opened| (bundle.version, opened)))
            .transpose()
    }) {
        Ok(Some((version, opened))) => {
            return Ok(Installed {
                catalog: opened.catalog,
                music: opened.music,
                source: Source::Bundle(version),
                refused: None,
                held: opened.held,
            });
        }
        Ok(None) => {}
        Err(error) => refused = Some(error.to_string()),
    }
    Ok(Installed {
        catalog: Catalog::embedded()?,
        music: Music::embedded()?,
        source: Source::Embedded,
        refused,
        held: Vec::new(),
    })
}

/// Check a bundle and its signature, and put both in the cache when the
/// bundle is newer than the catalog in use.
///
/// # Errors
///
/// [`crate::Error::CatalogBundle`] if [`Bundle::verify`] fails or if the
/// cache cannot be written.
pub fn install(json: &[u8], signature: &str) -> Result<Outcome> {
    install_to(&paths::catalog_dir(), json, signature)
}

/// [`install`], with the cache at `dir`.
///
/// # Errors
///
/// As [`install`].
pub fn install_to(dir: &Path, json: &[u8], signature: &str) -> Result<Outcome> {
    let bundle = Bundle::verify(json, signature)?;
    let current = load_from(dir)?;
    if !bundle.is_newer_than(current.version()) {
        let version = current.version().unwrap_or(&bundle.version).to_owned();
        return Ok(Outcome::Current(version));
    }
    std::fs::create_dir_all(dir).map_err(|e| io(dir, &e))?;
    write(&dir.join(SIGNATURE_FILE), signature.as_bytes())?;
    write(&dir.join(BUNDLE_FILE), json)?;
    Ok(Outcome::Installed(bundle.version))
}

/// Delete the cached bundle, so that the next start uses the embedded
/// catalog. Returns whether there was one.
///
/// # Errors
///
/// [`crate::Error::CatalogBundle`] if a file cannot be deleted.
pub fn reset() -> Result<bool> {
    reset_in(&paths::catalog_dir())
}

/// [`reset`], with the cache at `dir`.
///
/// # Errors
///
/// As [`reset`].
pub fn reset_in(dir: &Path) -> Result<bool> {
    let mut found = false;
    for name in [BUNDLE_FILE, SIGNATURE_FILE] {
        let path = dir.join(name);
        match std::fs::remove_file(&path) {
            Ok(()) => found = true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(io(&path, &e)),
        }
    }
    Ok(found)
}

fn cached(dir: &Path) -> Result<Option<Bundle>> {
    let json = match std::fs::read(dir.join(BUNDLE_FILE)) {
        Ok(json) => json,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(&dir.join(BUNDLE_FILE), &e)),
    };
    let path = dir.join(SIGNATURE_FILE);
    let signature = std::fs::read_to_string(&path).map_err(|e| io(&path, &e))?;
    Bundle::signed(&json, &signature, PUBLIC_KEY).map(Some)
}

/// Write to a sibling file and rename it, so that a reader never sees half a
/// file. The signature goes first: a bundle with a stale signature is refused.
fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let partial = PathBuf::from(format!("{}.partial", path.display()));
    std::fs::write(&partial, bytes).map_err(|e| io(&partial, &e))?;
    std::fs::rename(&partial, path).map_err(|e| io(path, &e))
}

fn io(path: &Path, error: &std::io::Error) -> crate::Error {
    refused(format!("{}: {error}", path.display()))
}
