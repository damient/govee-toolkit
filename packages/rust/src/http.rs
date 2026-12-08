//! The HTTP client of the crate.

use std::sync::OnceLock;
use std::time::Duration;

/// One client for every request, so the requests share its connections.
pub(crate) fn client() -> reqwest::Result<reqwest::Client> {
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
