//! Download the latest catalog release.

use super::bundle::refused;
use super::{BUNDLE_FILE, SIGNATURE_FILE};
use crate::error::Result;

/// The release that always holds the latest catalog bundle.
pub const LATEST: &str =
    "https://github.com/damient/govee-toolkit/releases/download/catalog-latest";

/// Download the bundle and its signature from `base`, a URL without the file
/// name. Checks nothing: give the result to [`super::install`].
///
/// # Errors
///
/// [`crate::Error::CatalogBundle`] if a request fails or does not answer
/// `200`.
pub async fn fetch(base: &str) -> Result<(Vec<u8>, String)> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("govee-toolkit/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| refused(e.to_string()))?;
    let json = get(&client, base, BUNDLE_FILE).await?;
    let signature = get(&client, base, SIGNATURE_FILE).await?;
    let signature = String::from_utf8(signature)
        .map_err(|_| refused(format!("{SIGNATURE_FILE} is not UTF-8")))?;
    Ok((json, signature))
}

/// [`fetch`], then [`super::install`].
///
/// # Errors
///
/// As [`fetch`] and [`super::install`].
pub async fn update(base: &str) -> Result<super::Outcome> {
    let (json, signature) = fetch(base).await?;
    tokio::task::spawn_blocking(move || super::install(&json, &signature))
        .await
        .map_err(|e| refused(e.to_string()))?
}

async fn get(client: &reqwest::Client, base: &str, file: &str) -> Result<Vec<u8>> {
    let url = format!("{}/{file}", base.trim_end_matches('/'));
    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| refused(format!("{url}: {e}")))?;
    let status = response.status();
    if !status.is_success() {
        return Err(refused(format!("{url}: HTTP {status}")));
    }
    let body = response
        .bytes()
        .await
        .map_err(|e| refused(format!("{url}: {e}")))?;
    Ok(body.to_vec())
}
