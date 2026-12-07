use std::sync::OnceLock;
use std::time::Duration;

use super::{Error, Scene, cache, icon};

const LIBRARY: &str = "https://app2.govee.com/appsku/v1/light-effect-libraries";
/// Without this header the endpoint answers an empty list. 5.6.01, 7.0.0 and
/// 7.6.20 gave the same answer (2026-11-25).
const APP_VERSION: (&str, &str) = ("AppVersion", "7.6.20");

/// Fetch the library of `sku` and store it in the cache. The request carries
/// no account and no key.
///
/// # Errors
///
/// [`Error::Fetch`] if the request fails or the answer is empty,
/// [`Error::Unreadable`] if the answer is not a library, and [`Error::BadSku`].
pub async fn fetch(sku: &str) -> Result<Vec<Scene>, Error> {
    let path = cache::file(sku)?;
    let failed = |reason: String| Error::Fetch {
        sku: sku.to_owned(),
        reason,
    };
    let response = client()
        .map_err(|e| failed(e.to_string()))?
        // `cache::file` admits only characters that a query string carries as they are.
        .get(format!("{LIBRARY}?sku={sku}"))
        .header(APP_VERSION.0, APP_VERSION.1)
        .send()
        .await
        .map_err(|e| failed(e.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(failed(format!("HTTP {status}")));
    }
    let text = response.text().await.map_err(|e| failed(e.to_string()))?;
    let scenes = super::parse(sku, &text, std::path::Path::new(LIBRARY))?;
    if scenes.is_empty() {
        return Err(failed(
            "the answer lists no scene for this model".to_owned(),
        ));
    }
    cache::write(&path, &text)?;
    Ok(scenes)
}

/// An icon larger than this is refused.
const ICON_MAX_BYTES: usize = 1 << 20;

/// One client for every request, so the requests share its connections.
fn client() -> reqwest::Result<reqwest::Client> {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    if let Some(client) = CLIENT.get() {
        return Ok(client.clone());
    }
    let built = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent(concat!("govee-toolkit/", env!("CARGO_PKG_VERSION")))
        .build()?;
    Ok(CLIENT.get_or_init(|| built).clone())
}

/// The icon at `url`, from the cache, or else fetched and stored in the
/// cache. `url` comes from [`super::icon_url`].
///
/// # Errors
///
/// [`Error::Fetch`] if `url` is not an `https` address with a file name, if
/// the request fails, or if the answer is not a PNG, JPEG or WebP image of 1
/// MiB at most. [`Error::Unreadable`] if the cache does not read or write.
pub async fn fetch_icon(url: &str) -> Result<Vec<u8>, Error> {
    let path = icon::file(url)?;
    if let Some(bytes) = icon::read(path.clone())? {
        return Ok(bytes);
    }
    let failed = |reason: String| Error::Fetch {
        sku: String::new(),
        reason: format!("icon `{url}`: {reason}"),
    };
    let response = client()
        .map_err(|e| failed(e.to_string()))?
        .get(url)
        .send()
        .await
        .map_err(|e| failed(e.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(failed(format!("HTTP {status}")));
    }
    let bytes = response.bytes().await.map_err(|e| failed(e.to_string()))?;
    if bytes.len() > ICON_MAX_BYTES || icon::image_type(&bytes).is_none() {
        return Err(failed("the answer is not an image".to_owned()));
    }
    cache::write(&path, &bytes)?;
    Ok(bytes.to_vec())
}
