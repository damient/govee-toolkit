//! The state of the catalog, as the bindings, the server and `govee catalog
//! status --json` report it.

use serde_json::{Value, json};

use super::{Installed, Outcome};
use crate::codec::CATALOG_VERSION;

impl Installed {
    /// `version`, `source` (`embedded` or `bundle`), `embedded` (the version
    /// of the build), `refused` and `held`.
    #[must_use]
    pub fn report(&self) -> Value {
        json!({
            "version": self.version(),
            "source": self.source.as_str(),
            "embedded": CATALOG_VERSION,
            "refused": self.refused,
            "held": self.held,
        })
    }
}

impl Outcome {
    /// `outcome` (`installed` or `current`) and `version`.
    #[must_use]
    pub fn report(&self) -> Value {
        let (outcome, version) = match self {
            Self::Installed(version) => ("installed", version),
            Self::Current(version) => ("current", version),
        };
        json!({ "outcome": outcome, "version": version })
    }
}
