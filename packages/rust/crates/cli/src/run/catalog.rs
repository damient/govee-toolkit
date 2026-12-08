use std::path::Path;

use govee_toolkit::codec::CATALOG_VERSION;
use govee_toolkit::exit::{Failure, Writer};
use govee_toolkit::installed::{
    self, BUNDLE_FILE, Held, Installed, Outcome, SIGNATURE_FILE, Source,
};
use serde_json::json;

use crate::cli::Catalog;

pub(super) async fn run(writer: Writer, action: &Catalog) -> Result<(), Failure> {
    match action {
        Catalog::Status => status(writer, &installed::load()?),
        Catalog::Update { from } => {
            let (json, signature) = match from {
                Some(dir) => read(dir)?,
                None => installed::fetch(installed::LATEST).await?,
            };
            match installed::install(&json, &signature)? {
                Outcome::Installed(version) => writer.emit(
                    &json!({ "installed": version }),
                    &format!("catalog {version} installed: the next start uses it"),
                ),
                Outcome::Current(version) => writer.emit(
                    &json!({ "current": version }),
                    &format!("catalog {version} is in use: nothing to install"),
                ),
            }
        }
        Catalog::Reset => {
            let removed = installed::reset()?;
            let text = if removed {
                "cached catalog deleted: the next start uses the embedded catalog"
            } else {
                "no cached catalog: the embedded catalog is in use"
            };
            writer.emit(&json!({ "removed": removed }), text);
        }
    }
    Ok(())
}

fn status(writer: Writer, installed: &Installed) {
    let version = installed.version().unwrap_or("unknown");
    let source = match installed.source {
        Source::Embedded => "embedded",
        Source::Bundle(_) => "bundle",
    };
    let embedded = CATALOG_VERSION.unwrap_or("unknown");
    let mut lines = vec![format!("catalog {version} ({source}), embedded {embedded}")];
    if let Some(reason) = &installed.refused {
        lines.push(format!("cached bundle set aside: {reason}"));
    }
    lines.extend(installed.held.iter().map(held));
    writer.emit(&installed.report(), &lines.join("\n"));
}

fn held(held: &Held) -> String {
    let what = if held.kept_own {
        "this build's own copy applies"
    } else {
        "not loaded"
    };
    format!(
        "{} needs govee-toolkit {}: {what}",
        held.file, held.requires
    )
}

fn read(dir: &Path) -> Result<(Vec<u8>, String), Failure> {
    let file = |name: &str| {
        let path = dir.join(name);
        std::fs::read(&path).map_err(|e| Failure::usage(format!("{}: {e}", path.display())))
    };
    let signature = String::from_utf8(file(SIGNATURE_FILE)?)
        .map_err(|_| Failure::usage(format!("{SIGNATURE_FILE} is not UTF-8")))?;
    Ok((file(BUNDLE_FILE)?, signature))
}
