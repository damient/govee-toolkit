// A doc comment here is the JSDoc, which names the error codes in prose.
#![allow(clippy::missing_errors_doc)]

use govee_toolkit::installed::{self, LATEST};
use napi::Env;
use napi::bindgen_prelude::PromiseRaw;
use napi_derive::napi;

use crate::errors::map;
use crate::promise::promise;

/// The catalog in use: `version`, `source` (`embedded` or `bundle`),
/// `embedded`, `refused` (why a cached bundle was set aside) and `held` (the
/// files that need a later build). Reads no network.
#[napi(
    ts_return_type = "{ version: string | null; source: \"embedded\" | \"bundle\"; embedded: string | null; refused: string | null; held: { file: string; requires: string; kept_own: boolean }[] }"
)]
pub fn catalog_status(env: &Env) -> napi::Result<serde_json::Value> {
    Ok(map(env, installed::load())?.report())
}

/// Download the latest signed catalog, check it and install it when it is
/// newer. A `Catalog` or a `Govee` made before keeps its catalog: the next
/// one uses the update. Rejects with `catalog_bundle` when the download, the
/// signature or the files fail.
#[napi(ts_return_type = "Promise<{ outcome: \"installed\" | \"current\"; version: string }>")]
pub fn update_catalog(env: &Env) -> napi::Result<PromiseRaw<'_, serde_json::Value>> {
    promise(
        env,
        async move { Ok(installed::update(LATEST).await?.report()) },
    )
}

/// Delete the installed bundle, so that the next start uses the embedded
/// catalog. Returns whether there was one.
#[napi]
pub fn reset_catalog(env: &Env) -> napi::Result<bool> {
    map(env, installed::reset())
}
