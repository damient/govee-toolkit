//! The signed catalog bundle: `src/installed/`, with a key made here.
#![cfg(feature = "transport")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use govee_toolkit::Error;
use govee_toolkit::codec::{CATALOG_VERSION, SCHEMA_VERSION};
use govee_toolkit::installed::{
    BUNDLE_FORMAT, Bundle, SIGNATURE_FILE, Source, install_to, load_from, reset_in,
};
use minisign::{KeyAlgorithm, KeyPair};

fn devices() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../devices")
}

fn files(dir: &Path) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().unwrap().to_str().unwrap().to_owned();
        if path.extension().is_some_and(|e| e == "yaml") && name != "schema.yaml" {
            out.insert(name, std::fs::read_to_string(&path).unwrap());
        }
    }
    out
}

fn bundle(version: &str) -> Bundle {
    let root = devices();
    Bundle {
        format: BUNDLE_FORMAT,
        version: version.to_owned(),
        schema_version: SCHEMA_VERSION,
        devices: files(&root),
        families: files(&root.join("families")),
        listed: files(&root.join("listed")),
        music: files(&root.join("music")),
    }
}

struct Signer {
    pair: KeyPair,
}

impl Signer {
    fn new() -> Self {
        Self {
            pair: KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).unwrap(),
        }
    }

    fn key(&self) -> String {
        self.pair.pk.to_box().unwrap().into_string()
    }

    fn sign(&self, json: &[u8]) -> String {
        minisign::sign(None, &self.pair.sk, Cursor::new(json), None, None)
            .unwrap()
            .to_string()
    }
}

fn scratch() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "govee-catalog-bundle-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn a_signed_bundle_of_the_repository_loads() {
    let signer = Signer::new();
    let json = serde_json::to_vec(&bundle("2999-01-01")).unwrap();
    let read = Bundle::verify_with(&json, &signer.sign(&json), &signer.key()).unwrap();
    assert_eq!(read, bundle("2999-01-01"));
    assert!(read.is_newer());
    let opened = read.open().unwrap();
    assert!(opened.catalog.device("H6008").is_ok());
    assert_eq!(opened.held, []);
}

#[test]
fn a_changed_byte_fails_the_signature() {
    let signer = Signer::new();
    let json = serde_json::to_vec(&bundle("2999-01-01")).unwrap();
    let signature = signer.sign(&json);
    let mut tampered = json.clone();
    let last = tampered.len() - 2;
    *tampered.get_mut(last).unwrap() ^= 1;
    let error = Bundle::verify_with(&tampered, &signature, &signer.key()).unwrap_err();
    assert!(matches!(error, Error::CatalogBundle { .. }), "{error}");
}

#[test]
fn another_key_fails_the_signature() {
    let json = serde_json::to_vec(&bundle("2999-01-01")).unwrap();
    let signature = Signer::new().sign(&json);
    let error = Bundle::verify_with(&json, &signature, &Signer::new().key()).unwrap_err();
    assert!(error.to_string().contains("signature"), "{error}");
}

#[test]
fn a_later_schema_asks_for_a_later_build() {
    let signer = Signer::new();
    let mut later = bundle("2999-01-01");
    later.schema_version = SCHEMA_VERSION + 1;
    let json = serde_json::to_vec(&later).unwrap();
    let error = Bundle::verify_with(&json, &signer.sign(&json), &signer.key()).unwrap_err();
    assert!(error.to_string().contains("update the package"), "{error}");
}

#[test]
fn a_tie_goes_to_the_build() {
    assert!(!bundle(CATALOG_VERSION.unwrap()).is_newer());
    assert!(!bundle("2000-01-01").is_newer());
    assert!(bundle("2000-01-01").is_newer_than(None));
}

#[test]
fn a_cached_bundle_with_a_bad_signature_leaves_the_embedded_catalog() {
    let dir = scratch();
    std::fs::create_dir_all(&dir).unwrap();
    let json = serde_json::to_vec(&bundle("2999-01-01")).unwrap();
    std::fs::write(dir.join("catalog-bundle.json"), &json).unwrap();
    std::fs::write(dir.join(SIGNATURE_FILE), Signer::new().sign(&json)).unwrap();

    let installed = load_from(&dir).unwrap();
    assert_eq!(installed.source, Source::Embedded);
    assert!(installed.refused.is_some());

    assert!(reset_in(&dir).unwrap());
    assert!(!reset_in(&dir).unwrap());
    let installed = load_from(&dir).unwrap();
    assert_eq!(installed.refused, None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn install_refuses_what_the_build_key_did_not_sign() {
    let dir = scratch();
    let json = serde_json::to_vec(&bundle("2999-01-01")).unwrap();
    let error = install_to(&dir, &json, &Signer::new().sign(&json)).unwrap_err();
    assert!(matches!(error, Error::CatalogBundle { .. }), "{error}");
    assert!(!dir.exists());
}

#[test]
fn a_key_this_build_does_not_know_refuses_the_bundle() {
    let mut later = bundle("2999-01-01");
    later
        .devices
        .get_mut("H6008.yaml")
        .unwrap()
        .push_str("\nfuture_key: 1\n");
    let error = later.open().unwrap_err();
    assert!(error.to_string().contains("future_key"), "{error}");
}

/// A key that only a later build knows, behind a `requires:` that this build
/// does not meet.
fn later(yaml: &str) -> String {
    yaml.replacen(
        "schema_version: 1",
        "schema_version: 1\nrequires: \"99.0\"",
        1,
    ) + "\nfuture_key: 1\n"
}

#[test]
fn a_file_for_a_later_build_keeps_the_own_copy_and_loads_the_rest() {
    let mut bundle = bundle("2999-01-01");
    let own = bundle.devices["H6008.yaml"].clone();
    bundle.devices.insert("H6008.yaml".to_owned(), later(&own));
    let added = later(&own.replace("sku: \"H6008\"", "sku: \"H9999\""));
    bundle.devices.insert("H9999.yaml".to_owned(), added);

    let opened = bundle.open().unwrap();
    assert!(opened.catalog.device("H6008").is_ok());
    assert!(opened.catalog.device("H9999").is_err());
    assert!(opened.catalog.device("H6022").is_ok());
    let held: Vec<(&str, bool)> = opened
        .held
        .iter()
        .map(|held| (held.file.as_str(), held.kept_own))
        .collect();
    assert_eq!(held, [("H6008.yaml", true), ("H9999.yaml", false)]);
}

#[test]
fn a_requires_that_this_build_meets_loads_the_file() {
    let mut bundle = bundle("2999-01-01");
    let file = bundle.devices["H6008.yaml"].replacen(
        "schema_version: 1",
        &format!(
            "schema_version: 1\nrequires: \"{}\"",
            govee_toolkit::VERSION
        ),
        1,
    );
    bundle.devices.insert("H6008.yaml".to_owned(), file);
    let opened = bundle.open().unwrap();
    assert_eq!(opened.held, []);
    assert!(opened.catalog.device("H6008").unwrap().requires.is_some());
}
