//! `requires:` in a bundle. A file that needs a later build stays out, and
//! this build keeps its own copy of the file, if it has one.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::codec::Requires;

/// A file of a bundle that this build keeps out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Held {
    /// The file name, such as `H6008.yaml`.
    pub file: String,
    /// The build that the file needs.
    pub requires: Requires,
    /// Whether this build uses its own copy of the file in its place.
    pub kept_own: bool,
}

#[derive(Deserialize)]
struct Peek {
    #[serde(default)]
    requires: Option<Requires>,
}

/// The `(name, YAML)` pairs that this build loads. A file that does not parse
/// goes through: the full load reports it.
pub(super) fn select<'a>(
    files: &'a BTreeMap<String, String>,
    embedded: &'a [(&'static str, &'static str)],
    held: &mut Vec<Held>,
) -> Vec<(&'a str, &'a str)> {
    let mut out = Vec::with_capacity(files.len());
    for (name, yaml) in files {
        let requires = serde_norway::from_str::<Peek>(yaml)
            .ok()
            .and_then(|peek| peek.requires)
            .filter(|requires| !requires.is_met());
        let Some(requires) = requires else {
            out.push((name.as_str(), yaml.as_str()));
            continue;
        };
        let own = embedded.iter().find(|(file, _)| *file == name.as_str());
        if let Some((file, text)) = own {
            out.push((file, text));
        }
        held.push(Held {
            file: name.clone(),
            requires,
            kept_own: own.is_some(),
        });
    }
    out
}
