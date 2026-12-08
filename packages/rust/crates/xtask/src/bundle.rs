//! `xtask bundle` and `xtask keygen`: the signed catalog release that
//! `govee catalog update` installs. `docs/catalog-updates.md`.
//!
//! The layout is `govee_toolkit::installed::Bundle`, which this task cannot
//! name: that module needs the `transport` feature. The release workflow
//! installs the result with the CLI before it uploads it, so a layout that
//! drifts fails there.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::{env, fs, process};

use govee_toolkit::codec::{CATALOG_VERSION, SCHEMA_VERSION};
use minisign::{KeyPair, PublicKeyBox, SecretKeyBox};

use crate::{build_catalog, read, yaml_files};

/// The variable that holds the secret key, as the text of a minisign secret
/// key file with no password.
const SECRET_ENV: &str = "CATALOG_SIGNING_KEY";

/// `xtask bundle [--tag <tag>] [--sign] [out]`. `--tag` fails unless the tag
/// is `catalog-<version>`.
pub(crate) fn bundle(root: &Path, args: &[String]) {
    let devices = root.join("devices");
    // Refuse a catalog that does not load before anything is written.
    build_catalog(&devices);

    let version = CATALOG_VERSION.unwrap_or_else(|| {
        panic!("no date heading under `## Catalog` in CHANGELOG.md");
    });
    if let Some(tag) = value(args, "--tag")
        && tag != format!("catalog-{version}")
    {
        eprintln!("error: tag {tag} against catalog {version}; expected catalog-{version}");
        process::exit(1);
    }

    let document = serde_json::json!({
        "format": 1,
        "version": version,
        "schema_version": SCHEMA_VERSION,
        "devices": files(&devices),
        "families": files(&devices.join("families")),
        "listed": files(&devices.join("listed")),
        "music": files(&devices.join("music")),
    });
    let out = args
        .iter()
        .skip(1)
        .filter(|a| !a.starts_with("--"))
        .find(|a| Some(a.as_str()) != value(args, "--tag"))
        .map_or_else(|| root.join("dist"), PathBuf::from);
    fs::create_dir_all(&out).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    let json = serde_json::to_vec(&document).expect("serialize the bundle");
    let path = out.join("catalog-bundle.json");
    fs::write(&path, &json).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    println!("catalog {version} -> {}", path.display());

    if args.iter().any(|a| a == "--sign") {
        sign(&json, version, &out.join("catalog-bundle.json.minisig"));
    }
}

fn files(dir: &Path) -> BTreeMap<String, String> {
    if !dir.is_dir() {
        return BTreeMap::new();
    }
    yaml_files(dir)
        .iter()
        .map(|path| {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .expect("a UTF-8 file name");
            (name.to_owned(), read(path))
        })
        .collect()
}

fn sign(json: &[u8], version: &str, out: &Path) {
    let secret = env::var(SECRET_ENV).unwrap_or_else(|_| panic!("{SECRET_ENV} is not set"));
    let secret = SecretKeyBox::from_string(&secret)
        .and_then(SecretKeyBox::into_unencrypted_secret_key)
        .unwrap_or_else(|e| panic!("{SECRET_ENV}: {e}"));
    let comment = format!("govee-toolkit catalog {version}");
    let signature = minisign::sign(None, &secret, Cursor::new(json), Some(&comment), None)
        .unwrap_or_else(|e| panic!("sign the bundle: {e}"));
    fs::write(out, signature.to_string()).unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    println!("signature -> {}", out.display());
}

/// `xtask keygen <secret file>`: a new key pair. The public key replaces
/// `packages/rust/catalog.pub`. The secret file must not exist yet, and it
/// must stay out of the repository.
pub(crate) fn keygen(root: &Path, args: &[String]) {
    let Some(secret) = args.get(1).map(PathBuf::from) else {
        eprintln!("usage: xtask keygen <secret file outside the repository>");
        process::exit(2);
    };
    let absolute = env::current_dir()
        .expect("the current folder")
        .join(&secret);
    if absolute.starts_with(root) {
        eprintln!("error: {} is inside the repository", secret.display());
        process::exit(2);
    }
    let pair = KeyPair::generate_unencrypted_keypair().expect("generate a key pair");
    let secret_box: SecretKeyBox = pair
        .sk
        .to_box(Some("govee-toolkit catalog signing key"))
        .expect("encode the secret key");
    let public_box: PublicKeyBox = pair.pk.to_box().expect("encode the public key");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options
        .open(&secret)
        .and_then(|mut file| {
            std::io::Write::write_all(&mut file, secret_box.into_string().as_bytes())
        })
        .unwrap_or_else(|e| panic!("{}: {e}", secret.display()));
    let public = root.join("packages/rust/catalog.pub");
    fs::write(&public, public_box.into_string())
        .unwrap_or_else(|e| panic!("{}: {e}", public.display()));
    println!("secret key -> {}", secret.display());
    println!("public key -> {}", public.display());
}

fn value<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    let at = args.iter().position(|a| a == flag)?;
    args.get(at + 1).map(String::as_str)
}
