//! `POST /v1/e` of the statistics endpoint. A failure stays silent: the
//! queue keeps the batch, or drops it when the endpoint refuses it.

use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::CONTENT_TYPE;
use serde::Serialize;

use super::queue::{Batch, Event, Shell};

/// The endpoint answers in well under this, or the send waits for later.
const TIMEOUT: Duration = Duration::from_secs(10);
const CONNECT: Duration = Duration::from_secs(5);
/// The first wait after a failure. Each failure doubles it, up to [`LONGEST`].
const FIRST: Duration = Duration::from_secs(60);
const LONGEST: Duration = Duration::from_secs(60 * 60);

/// What the queue does with a batch after the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// The endpoint took the batch.
    Sent,
    /// The endpoint refused the batch: a new try gets the same answer.
    Refused,
    /// Keep the batch and try again after [`backoff`].
    Later,
}

/// `None` is a network failure.
pub(crate) fn verdict(status: Option<StatusCode>) -> Verdict {
    match status {
        Some(status) if status.is_success() => Verdict::Sent,
        Some(StatusCode::TOO_MANY_REQUESTS) | None => Verdict::Later,
        Some(status) if status.is_server_error() => Verdict::Later,
        // 400, 413 and any other refusal: a loop on it helps nobody.
        Some(_) => Verdict::Refused,
    }
}

/// The wait after `failures` failures in a row, 1 or more.
pub(crate) fn backoff(failures: u32) -> Duration {
    let factor = 2_u32.saturating_pow(failures.saturating_sub(1));
    FIRST.saturating_mul(factor).min(LONGEST)
}

#[derive(Serialize)]
struct Payload<'a> {
    app: &'static str,
    v: &'static str,
    sent_at: u64,
    ctx: Context<'a>,
    events: &'a [Event],
}

#[derive(Serialize)]
struct Context<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    ua: Option<&'a str>,
    os: &'static str,
    arch: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    shell: Option<Shell>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wd: Option<bool>,
}

pub(crate) fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(TIMEOUT)
        .connect_timeout(CONNECT)
        .user_agent(concat!("govee-server/", env!("CARGO_PKG_VERSION")))
        .build()
}

pub(crate) fn body(batch: &Batch, sent_at: u64) -> Vec<u8> {
    let payload = Payload {
        app: "studio",
        v: env!("CARGO_PKG_VERSION"),
        sent_at,
        ctx: Context {
            ua: batch.client.ua.as_deref(),
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            shell: batch.client.shell,
            wd: batch.client.wd,
        },
        events: &batch.events,
    };
    serde_json::to_vec(&payload).unwrap_or_default()
}

pub(crate) async fn send(client: &reqwest::Client, url: &str, body: Vec<u8>) -> Verdict {
    let sent = client
        .post(url)
        .header(CONTENT_TYPE, "application/json")
        .body(body)
        .send()
        .await;
    match sent {
        Ok(response) => verdict(Some(response.status())),
        Err(error) => {
            tracing::debug!("stats: send failed: {error}");
            verdict(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_answer_of_the_contract_gets_its_verdict() {
        let of = |code: u16| verdict(StatusCode::from_u16(code).ok());
        assert_eq!(of(204), Verdict::Sent);
        assert_eq!(of(200), Verdict::Sent);
        assert_eq!(of(400), Verdict::Refused);
        assert_eq!(of(413), Verdict::Refused);
        assert_eq!(of(404), Verdict::Refused);
        assert_eq!(of(429), Verdict::Later);
        assert_eq!(of(500), Verdict::Later);
        assert_eq!(of(503), Verdict::Later);
        assert_eq!(verdict(None), Verdict::Later);
    }

    #[test]
    fn the_wait_doubles_up_to_an_hour() {
        assert_eq!(backoff(1), Duration::from_secs(60));
        assert_eq!(backoff(2), Duration::from_secs(120));
        assert_eq!(backoff(4), Duration::from_secs(480));
        assert_eq!(backoff(10), LONGEST);
        assert_eq!(backoff(u32::MAX), LONGEST);
    }
}
