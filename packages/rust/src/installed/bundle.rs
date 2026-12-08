//! The catalog bundle: every file of `devices/` at one catalog release, in one
//! JSON document, with a minisign signature beside it.

use std::collections::BTreeMap;

use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};

use super::select::{Held, select};
use crate::codec::music::Music;
use crate::codec::{
    CATALOG_VERSION, Catalog, EMBEDDED, EMBEDDED_FAMILIES, EMBEDDED_LISTINGS, EMBEDDED_MUSIC,
    SCHEMA_VERSION,
};
use crate::error::{Error, Result};

/// The bundle layout that this build reads. A bundle of another layout is
/// refused.
pub const BUNDLE_FORMAT: u32 = 1;

/// The key that signs a catalog release, as a minisign public key file. A
/// build with an empty file accepts no bundle.
pub const PUBLIC_KEY: &str = include_str!("../../catalog.pub");

/// One catalog release. Each map goes from a file name to its YAML.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    /// The layout of this document: [`BUNDLE_FORMAT`].
    pub format: u32,
    /// The catalog version, as `YYYY-MM-DD`.
    pub version: String,
    /// The device file schema that the files declare.
    pub schema_version: u32,
    /// `devices/*.yaml`.
    pub devices: BTreeMap<String, String>,
    /// `devices/families/*.yaml`.
    pub families: BTreeMap<String, String>,
    /// `devices/listed/*.yaml`.
    pub listed: BTreeMap<String, String>,
    /// `devices/music/*.yaml`.
    pub music: BTreeMap<String, String>,
}

impl Bundle {
    /// Check `signature` against [`PUBLIC_KEY`], then read `json`.
    ///
    /// # Errors
    ///
    /// [`Error::CatalogBundle`] if the build carries no key, if the signature
    /// does not match, or if [`Bundle::open`] fails.
    pub fn verify(json: &[u8], signature: &str) -> Result<Self> {
        Self::verify_with(json, signature, PUBLIC_KEY)
    }

    /// [`Bundle::verify`] against another minisign public key file.
    ///
    /// # Errors
    ///
    /// As [`Bundle::verify`].
    pub fn verify_with(json: &[u8], signature: &str, key: &str) -> Result<Self> {
        let bundle = Self::signed(json, signature, key)?;
        bundle.open()?;
        Ok(bundle)
    }

    /// Check the signature and read the document, and nothing more.
    pub(crate) fn signed(json: &[u8], signature: &str, key: &str) -> Result<Self> {
        if key.trim().is_empty() {
            return Err(refused("this build carries no catalog key"));
        }
        let key = PublicKey::decode(key).map_err(|e| refused(format!("the key: {e}")))?;
        let signature =
            Signature::decode(signature).map_err(|e| refused(format!("the signature: {e}")))?;
        key.verify(json, &signature, false)
            .map_err(|e| refused(format!("the signature does not match: {e}")))?;
        serde_json::from_slice(json).map_err(|e| refused(format!("the document: {e}")))
    }

    /// Load the catalog and the music effects of this release.
    ///
    /// # Errors
    ///
    /// [`Error::CatalogBundle`] for a layout, a schema or a file that this
    /// build cannot read, which a later build of the SDK can. Also for a
    /// version that is not a date.
    pub fn open(&self) -> Result<Opened> {
        if self.format != BUNDLE_FORMAT {
            return Err(refused(format!(
                "layout {} where this build reads {BUNDLE_FORMAT}: update the package",
                self.format
            )));
        }
        if self.schema_version != SCHEMA_VERSION {
            return Err(refused(format!(
                "schema {} where this build reads {SCHEMA_VERSION}: update the package",
                self.schema_version
            )));
        }
        if !is_date(&self.version) {
            return Err(refused(format!(
                "version `{}` is not YYYY-MM-DD",
                self.version
            )));
        }
        let mut held = Vec::new();
        let devices = select(&self.devices, EMBEDDED, &mut held);
        let families = select(&self.families, EMBEDDED_FAMILIES, &mut held);
        let listed = select(&self.listed, EMBEDDED_LISTINGS, &mut held);
        let music = select(&self.music, EMBEDDED_MUSIC, &mut held);
        let unreadable = |e: crate::codec::Error| {
            refused(format!("{} does not load in this build: {e}", self.version))
        };
        Ok(Opened {
            catalog: Catalog::from_parts(devices, families, listed).map_err(unreadable)?,
            music: Music::from_sources(music).map_err(unreadable)?,
            held,
        })
    }

    /// Whether this release is later than the catalog of this build. A build
    /// with no catalog version counts as the oldest. A tie goes to the build.
    #[must_use]
    pub fn is_newer(&self) -> bool {
        self.is_newer_than(CATALOG_VERSION)
    }

    /// Whether this release is later than `version`, a `YYYY-MM-DD` date.
    #[must_use]
    pub fn is_newer_than(&self, version: Option<&str>) -> bool {
        version.is_none_or(|other| self.version.as_str() > other)
    }
}

/// What [`Bundle::open`] loads.
#[derive(Debug, Clone)]
pub struct Opened {
    /// The device catalog.
    pub catalog: Catalog,
    /// The music effects.
    pub music: Music,
    /// The files that need a later build. See [`Held`].
    pub held: Vec<Held>,
}

/// `YYYY-MM-DD`: fixed width, so two versions compare as strings.
fn is_date(version: &str) -> bool {
    let bytes = version.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

pub(crate) fn refused(reason: impl Into<String>) -> Error {
    Error::CatalogBundle {
        reason: reason.into(),
    }
}
