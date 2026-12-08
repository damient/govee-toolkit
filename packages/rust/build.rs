//! Embeds `devices/*.yaml`, `devices/families/`, `devices/listed/` and
//! `devices/music/`.
//!
//! The catalog is compiled in, so an SDK ships as a single artifact with no
//! data directory to install. A signed catalog release can replace it at run
//! time: `docs/catalog-updates.md`.
//!
//! The catalog version is the first date heading of the `## Catalog` section
//! of the root `CHANGELOG.md`, or `devices/VERSION` where the crate is built
//! outside the repository.
//!
//! A build script fails the build loudly: the no-panic rule of the library
//! does not apply here.
#![allow(clippy::expect_used, clippy::panic, clippy::format_push_string)]

use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let devices = devices_dir();
    println!("cargo:rerun-if-env-changed=GOVEE_DEVICES_DIR");
    println!("cargo:rerun-if-changed={}", devices.display());

    let mut entries: Vec<PathBuf> = fs::read_dir(&devices)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", devices.display()))
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        // schema.yaml is the reference template, not a device.
        .filter(|p| p.file_name().is_some_and(|n| n != "schema.yaml"))
        .collect();
    entries.sort();

    assert!(
        !entries.is_empty(),
        "no device files found in {}",
        devices.display()
    );

    let mut out = list("EMBEDDED", &entries);
    out.push_str(&list("EMBEDDED_FAMILIES", &sub_files(&devices, "families")));
    out.push_str(&list("EMBEDDED_LISTINGS", &sub_files(&devices, "listed")));
    out.push_str(&list("EMBEDDED_MUSIC", &sub_files(&devices, "music")));
    out.push_str(&format!(
        "/// The catalog version of this build: the date of its last catalog\n\
         /// entry, as `YYYY-MM-DD`. `None` where the build found no date.\n\
         pub const CATALOG_VERSION: Option<&str> = {:?};\n",
        catalog_version(&devices)
    ));

    let dest = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("devices.rs");
    fs::write(&dest, out).expect("write devices.rs");
}

fn sub_files(devices: &Path, name: &str) -> Vec<PathBuf> {
    let dir = devices.join(name);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "yaml"))
        .collect();
    files.sort();
    files
}

fn list(name: &str, paths: &[PathBuf]) -> String {
    let mut out = format!("pub(crate) static {name}: &[(&str, &str)] = &[\n");
    for path in paths {
        println!("cargo:rerun-if-changed={}", path.display());
        let file = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("utf-8 file name");
        out.push_str(&format!(
            "    ({file:?}, include_str!({:?})),\n",
            path.display().to_string()
        ));
    }
    out.push_str("];\n");
    out
}

fn catalog_version(devices: &Path) -> Option<String> {
    // Watch `VERSION` only when it exists: cargo takes a missing file as
    // changed and rebuilds the crate on each run. The rule on `devices`
    // catches a new one.
    let vendored = devices.join("VERSION");
    if let Ok(text) = fs::read_to_string(&vendored) {
        println!("cargo:rerun-if-changed={}", vendored.display());
        return Some(text.trim().to_owned());
    }
    let changelog = devices.parent()?.join("CHANGELOG.md");
    println!("cargo:rerun-if-changed={}", changelog.display());
    let text = fs::read_to_string(changelog).ok()?;
    text.lines()
        .skip_while(|line| *line != "## Catalog")
        .find_map(|line| line.strip_prefix("### "))
        .map(|date| date.trim().to_owned())
}

/// `GOVEE_DEVICES_DIR` wins, so a vendored copy can be used when the crate is
/// built outside the monorepo.
fn devices_dir() -> PathBuf {
    if let Some(dir) = env::var_os("GOVEE_DEVICES_DIR") {
        return PathBuf::from(dir);
    }
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    // packages/rust -> packages -> the repository root.
    let root = manifest
        .ancestors()
        .nth(2)
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();
    let in_tree = root.join("devices");
    if in_tree.is_dir() {
        return in_tree;
    }
    // Published from crates.io the layout is flattened: `include` carries the
    // catalog along, next to the manifest.
    manifest.join("devices")
}
