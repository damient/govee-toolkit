//! The catalog bundle: every file of `devices/` at one catalog release, in one
//! JSON document, with a minisign signature beside it. `xtask bundle` writes
//! it, and `crate::installed` checks and loads it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The catalog bundle layout that this build reads. A bundle of another
/// layout is refused.
pub const BUNDLE_FORMAT: u32 = 1;
/// The file name of the catalog bundle, in the cache and on a release.
pub const BUNDLE_FILE: &str = "catalog-bundle.json";
/// The file name of the signature of the catalog bundle.
pub const SIGNATURE_FILE: &str = "catalog-bundle.json.minisig";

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
