//! `xtask requires [--write] [--against <crate dir>]`: the lowest `requires:`
//! that each file of the catalog needs. `docs/catalog-updates.md`.
//!
//! The task loads the bundle of the working tree with each published
//! `govee-toolkit` that reads a bundle, from the oldest. When a build refuses
//! the bundle, the file that the error names gets the next version as its
//! `requires:`, and the load runs again. The task downloads each version from
//! crates.io.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{self, Command, Stdio};
use std::{env, fs};

use govee_toolkit::codec::{Bundle, CATALOG_VERSION, Requires};

/// The first `govee-toolkit` that reads a catalog bundle.
const FIRST: Requires = Requires {
    major: 1,
    minor: 21,
    patch: 0,
};

/// The exit code of the probe when the build refuses the bundle.
const REFUSED: i32 = 3;

const SECTIONS: [(&str, &str); 4] = [
    ("devices", "devices"),
    ("families", "devices/families"),
    ("listed", "devices/listed"),
    ("music", "devices/music"),
];

/// A file of the bundle: its section and its name.
type Key = (&'static str, String);

enum Source {
    Published,
    Local(PathBuf),
}

pub(crate) fn requires(root: &Path, args: &[String]) {
    let write = args.iter().any(|a| a == "--write");
    let version = CATALOG_VERSION.unwrap_or_else(|| {
        panic!("no date heading under `## Catalog` in CHANGELOG.md");
    });
    let mut bundle = crate::bundle::document(&root.join("devices"), version);
    let declared = strip(&mut bundle);
    let tagged = tags(root);
    let builds = builds(&tagged, value(args, "--against"));
    let working: Requires = govee_toolkit::VERSION
        .parse()
        .unwrap_or_else(|e| panic!("the crate version: {e}"));
    let unreleased = (!tagged.contains(&working)).then_some(working);

    let probes = root.join("packages/rust/target/requires-probe");
    fs::create_dir_all(&probes).unwrap_or_else(|e| panic!("{}: {e}", probes.display()));
    let path = probes.join("catalog-bundle.json");
    let mut needed: BTreeMap<Key, Requires> = BTreeMap::new();
    if builds.is_empty() {
        println!("No published govee-toolkit reads a catalog bundle yet (the first is {FIRST}).");
    }
    for (at, (build, source)) in builds.iter().enumerate() {
        loop {
            let json = serde_json::to_vec(&with(&bundle, &needed)).expect("serialize the bundle");
            fs::write(&path, json).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let Err(message) = probe(&probes, *build, source, &path) else {
                println!("govee-toolkit {build} loads the catalog");
                break;
            };
            let Some(key) = blame(&bundle, &message) else {
                fail(&format!(
                    "govee-toolkit {build} refuses the bundle, and the error names no file: {message}"
                ));
            };
            let next = builds
                .get(at + 1)
                .map(|(next, _)| *next)
                .or(unreleased.filter(|next| next > build));
            let Some(next) = next else {
                fail(&format!(
                    "{}/{}: govee-toolkit {build} refuses it, and no later version exists. \
                     Cut a rust version, then run the task again.\n  {message}",
                    key.0, key.1
                ));
            };
            if needed.get(&key) == Some(&next) {
                fail(&format!(
                    "govee-toolkit {build} refuses {} with `requires: {next}`: {message}",
                    key.1
                ));
            }
            needed.insert(key, next);
        }
    }
    report(root, &declared, &needed, write);
}

/// Remove `requires:` from each file, and return the values it held.
fn strip(bundle: &mut Bundle) -> BTreeMap<Key, Requires> {
    let mut declared = BTreeMap::new();
    for (section, files) in sections(bundle) {
        for (name, yaml) in files.iter_mut() {
            let value: serde_norway::Value =
                serde_norway::from_str(yaml).unwrap_or_else(|e| panic!("{name}: {e}"));
            if let Some(found) = value.get("requires") {
                let found: Requires = serde_norway::from_value(found.clone())
                    .unwrap_or_else(|e| panic!("{name}: `requires:`: {e}"));
                declared.insert((section, name.clone()), found);
            }
            *yaml = set(yaml, None);
        }
    }
    declared
}

fn sections(bundle: &mut Bundle) -> [(&'static str, &mut BTreeMap<String, String>); 4] {
    [
        ("devices", &mut bundle.devices),
        ("families", &mut bundle.families),
        ("listed", &mut bundle.listed),
        ("music", &mut bundle.music),
    ]
}

fn with(bundle: &Bundle, needed: &BTreeMap<Key, Requires>) -> Bundle {
    let mut out = bundle.clone();
    for (section, files) in sections(&mut out) {
        for (name, yaml) in files.iter_mut() {
            if let Some(found) = needed.get(&(section, name.clone())) {
                *yaml = format!("requires: \"{}\"\n{yaml}", short(*found));
            }
        }
    }
    out
}

/// The file whose name the error carries. The longest name wins, so
/// `govee-lan-dimmable.yaml` is not taken for `govee-lan.yaml`.
fn blame(bundle: &Bundle, message: &str) -> Option<Key> {
    let mut copy = bundle.clone();
    sections(&mut copy)
        .into_iter()
        .flat_map(|(section, files)| files.keys().map(move |name| (section, name.clone())))
        .filter(|(_, name)| message.contains(name.as_str()))
        .max_by_key(|(_, name)| name.len())
}

/// The published versions of `govee-toolkit`, from the `rust-v*` tags.
fn tags(root: &Path) -> BTreeSet<Requires> {
    let output = Command::new("git")
        .args(["tag", "--list", "rust-v*"])
        .current_dir(root)
        .output()
        .unwrap_or_else(|e| panic!("git tag: {e}"));
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|tag| tag.strip_prefix("rust-v")?.parse().ok())
        .collect()
}

/// The builds to probe, from the oldest. `--against` replaces the published
/// build of the same version.
fn builds(tagged: &BTreeSet<Requires>, against: Option<&str>) -> Vec<(Requires, Source)> {
    let mut builds: BTreeMap<Requires, Source> = tagged
        .iter()
        .filter(|version| **version >= FIRST)
        .map(|version| (*version, Source::Published))
        .collect();
    if let Some(dir) = against {
        let dir = fs::canonicalize(dir).unwrap_or_else(|e| panic!("{dir}: {e}"));
        builds.insert(manifest_version(&dir), Source::Local(dir));
    }
    builds.into_iter().collect()
}

fn manifest_version(dir: &Path) -> Requires {
    let path = dir.join("Cargo.toml");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.lines()
        .find_map(|line| line.strip_prefix("version = \""))
        .and_then(|rest| rest.split('"').next())
        .and_then(|version| version.parse().ok())
        .unwrap_or_else(|| panic!("{}: no `version = \"X.Y.Z\"`", path.display()))
}

/// Load `bundle` with one build. `Err` carries the error of a refusal.
fn probe(probes: &Path, build: Requires, source: &Source, bundle: &Path) -> Result<(), String> {
    let (folder, dependency) = match source {
        Source::Published => (format!("v{build}"), format!("\"={build}\"")),
        Source::Local(dir) => (
            "local".to_owned(),
            format!("{{ path = \"{}\" }}", dir.display()),
        ),
    };
    let dir = probes.join(folder);
    let manifest = format!(
        "[package]\nname = \"requires-probe\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\
         publish = false\n\n[workspace]\n\n[dependencies]\n\
         govee-toolkit = {dependency}\nserde_json = \"1\"\n"
    );
    let main = format!(
        "fn main() {{\n    let path = std::env::args().nth(1).expect(\"the bundle\");\n    \
         let json = std::fs::read(path).expect(\"read the bundle\");\n    \
         let bundle: govee_toolkit::codec::Bundle =\n        \
         serde_json::from_slice(&json).expect(\"parse the bundle\");\n    \
         if let Err(e) = bundle.open() {{\n        println!(\"{{e}}\");\n        \
         std::process::exit({REFUSED});\n    }}\n}}\n"
    );
    keep(&dir.join("Cargo.toml"), &manifest);
    keep(&dir.join("src/main.rs"), &main);
    println!("govee-toolkit {build}: load the catalog");
    let output = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned()))
        .args(["run", "--quiet", "--manifest-path"])
        .arg(dir.join("Cargo.toml"))
        .arg("--")
        .arg(bundle)
        .env("CARGO_TARGET_DIR", probes.join("target"))
        .stderr(Stdio::inherit())
        .output()
        .unwrap_or_else(|e| panic!("cargo run: {e}"));
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    match output.status.code() {
        Some(0) => Ok(()),
        Some(REFUSED) => Err(stdout),
        _ => fail(&format!(
            "the probe of govee-toolkit {build} did not run: {}",
            output.status
        )),
    }
}

/// Write `text` unless the file holds it, so cargo does not build again.
fn keep(path: &Path, text: &str) {
    if fs::read_to_string(path).is_ok_and(|old| old == text) {
        return;
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{}: {e}", parent.display()));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

fn report(
    root: &Path,
    declared: &BTreeMap<Key, Requires>,
    needed: &BTreeMap<Key, Requires>,
    write: bool,
) {
    let keys: BTreeSet<&Key> = declared.keys().chain(needed.keys()).collect();
    let mut differ = Vec::new();
    for key in keys {
        let (old, new) = (declared.get(key), needed.get(key));
        if old == new {
            continue;
        }
        let show = |value: Option<&Requires>| value.map_or("none".to_owned(), |v| short(*v));
        println!(
            "{}/{}: requires {} (declared: {})",
            folder(key.0),
            key.1,
            show(new),
            show(old)
        );
        differ.push((key, new));
    }
    if differ.is_empty() {
        println!("Every `requires:` is the lowest that the published builds need.");
        return;
    }
    if !write {
        fail("run `cargo run -p xtask -- requires --write` to apply the values");
    }
    for (key, new) in differ {
        let path = root.join(folder(key.0)).join(&key.1);
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        fs::write(&path, set(&text, new.copied()))
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
}

fn folder(section: &str) -> &'static str {
    SECTIONS
        .iter()
        .find(|(name, _)| *name == section)
        .map_or("devices", |(_, folder)| folder)
}

/// `text` with `requires:` after its `schema_version:` line, or with none.
fn set(text: &str, value: Option<Requires>) -> String {
    let mut out = String::new();
    for line in text.lines() {
        if line.starts_with("requires:") {
            continue;
        }
        out.push_str(line);
        out.push('\n');
        if let Some(value) = value
            && line.starts_with("schema_version:")
        {
            out.push_str(&format!("requires: \"{}\"\n", short(value)));
        }
    }
    out
}

/// `1.21` for `1.21.0`, as `devices/schema.yaml` writes it.
fn short(version: Requires) -> String {
    if version.patch == 0 {
        format!("{}.{}", version.major, version.minor)
    } else {
        version.to_string()
    }
}

fn value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let at = args.iter().position(|a| a == flag)?;
    args.get(at + 1).map(String::as_str)
}

fn fail(message: &str) -> ! {
    eprintln!("error: {message}");
    process::exit(1);
}
