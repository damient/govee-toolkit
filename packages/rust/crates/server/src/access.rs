//! `/api/access`: the access code of 6 digits. A client on the network gives
//! the code once and keeps the cookie that the server answers. A new code
//! makes every cookie invalid. A client on this machine needs no code, and a
//! server with no code admits every client.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::share::Local;
use crate::{refuse, server, storage};

const COOKIE: &str = "studio_access";
/// 400 days, the longest life that a browser keeps. `GET /api/access` sends
/// the cookie again, so a client that opens Studio keeps it.
const MAX_AGE: u32 = 400 * 24 * 60 * 60;
const DIGITS: usize = 6;
/// Wrong codes that a client can send before it must wait.
const FREE_TRIES: u32 = 5;
const FIRST_WAIT: Duration = Duration::from_secs(30);
const LONGEST_WAIT: Duration = Duration::from_secs(15 * 60);
/// The table of wrong codes forgets every client above this size.
const CLIENTS_MAX: usize = 1024;

/// In `server.json`. `token` is the value of the cookie.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Code {
    salt: String,
    hash: String,
    token: String,
}

impl Code {
    fn new(code: &str) -> Self {
        let salt = uuid::Uuid::new_v4().simple().to_string();
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        Self {
            hash: hash(&salt, code),
            salt,
            token,
        }
    }

    fn matches(&self, code: &str) -> bool {
        same(hash(&self.salt, code).as_bytes(), self.hash.as_bytes())
    }
}

fn hash(salt: &str, code: &str) -> String {
    Sha256::digest(format!("{salt}:{code}"))
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

/// The time does not depend on where the two values differ.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}

fn cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
}

fn holds(code: &Code, headers: &HeaderMap) -> bool {
    cookie(headers).is_some_and(|token| same(token.as_bytes(), code.token.as_bytes()))
}

/// Whether the server admits a request from the network to `path`.
pub(crate) fn admits(code: Option<&Code>, path: &str, headers: &HeaderMap) -> bool {
    let api = path == "/api" || path.starts_with("/api/");
    !api || path == "/api/access"
        || path == "/api/access/login"
        || code.is_none_or(|code| holds(code, headers))
}

/// The 401 to a client that has no valid cookie. Studio reads `code`.
pub(crate) fn refuse_code() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "error": "this server asks for the access code", "code": "access_code" })),
    )
        .into_response()
}

fn with_cookie(mut response: Response, token: &str) -> Response {
    let value = format!("{COOKIE}={token}; Path=/; Max-Age={MAX_AGE}; HttpOnly; SameSite=Strict");
    if let Ok(value) = HeaderValue::from_str(&value) {
        response.headers_mut().append(header::SET_COOKIE, value);
    }
    response
}

#[derive(Debug, Default)]
struct Failures {
    count: u32,
    until: Option<Instant>,
}

#[derive(Debug)]
pub(crate) struct Access {
    server: Arc<server::Store>,
    failures: Mutex<HashMap<IpAddr, Failures>>,
}

impl Access {
    fn code(&self) -> Option<Code> {
        self.server.get().settings.access.clone()
    }

    /// The time that `ip` must still wait.
    fn wait(&self, ip: IpAddr) -> Option<Duration> {
        let failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        let until = failures.get(&ip)?.until?;
        until.checked_duration_since(Instant::now())
    }

    fn failed(&self, ip: IpAddr) {
        let mut failures = self.failures.lock().unwrap_or_else(PoisonError::into_inner);
        if failures.len() >= CLIENTS_MAX && !failures.contains_key(&ip) {
            failures.clear();
        }
        let entry = failures.entry(ip).or_default();
        entry.count = entry.count.saturating_add(1);
        if let Some(over) = entry.count.checked_sub(FREE_TRIES) {
            let wait = FIRST_WAIT
                .saturating_mul(2u32.saturating_pow(over.min(10)))
                .min(LONGEST_WAIT);
            entry.until = Some(Instant::now() + wait);
        }
    }

    fn passed(&self, ip: IpAddr) {
        self.failures
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&ip);
    }
}

type Peer = Option<Extension<ConnectInfo<SocketAddr>>>;

fn ip_of(peer: Peer) -> Option<IpAddr> {
    peer.map(|Extension(ConnectInfo(addr))| addr.ip().to_canonical())
}

fn state(set: bool, granted: bool) -> Json<Value> {
    Json(json!({ "set": set, "granted": granted }))
}

async fn read(
    State(access): State<Arc<Access>>,
    Extension(local): Extension<Local>,
    headers: HeaderMap,
) -> Response {
    let Some(code) = access.code() else {
        return state(false, true).into_response();
    };
    if holds(&code, &headers) {
        return with_cookie(state(true, true).into_response(), &code.token);
    }
    state(true, local.0).into_response()
}

#[derive(Debug, Deserialize)]
struct Login {
    code: String,
}

async fn login(State(access): State<Arc<Access>>, peer: Peer, Json(body): Json<Login>) -> Response {
    let Some(code) = access.code() else {
        return state(false, true).into_response();
    };
    let ip = ip_of(peer);
    if let Some(wait) = ip.and_then(|ip| access.wait(ip)) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "error": "too many wrong codes", "code": "access_wait", "wait_s": wait.as_secs() + 1 })),
        )
            .into_response();
    }
    if !code.matches(body.code.trim()) {
        if let Some(ip) = ip {
            access.failed(ip);
        }
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "the access code is wrong", "code": "access_wrong" })),
        )
            .into_response();
    }
    if let Some(ip) = ip {
        access.passed(ip);
    }
    with_cookie(state(true, true).into_response(), &code.token)
}

fn valid(code: &str) -> bool {
    code.len() == DIGITS && code.bytes().all(|byte| byte.is_ascii_digit())
}

/// `{ "code": "123456" }` sets the code, `{ "code": null }` removes it. The
/// caller gets the new cookie, and every other client must give the new code.
async fn set(State(access): State<Arc<Access>>, Json(body): Json<Value>) -> Response {
    let code = match body.get("code") {
        Some(Value::Null) => None,
        Some(Value::String(code)) if valid(code) => Some(Code::new(code)),
        _ => {
            return refuse(
                StatusCode::BAD_REQUEST,
                "expected { \"code\": \"<6 digits>\" | null }",
            );
        }
    };
    let store = Arc::clone(&access.server);
    let saved = code.clone();
    let written = storage::blocking(move || store.update(|server| server.settings.access = saved));
    if let Err(error) = written.await {
        return refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string());
    }
    match code {
        Some(code) => with_cookie(state(true, true).into_response(), &code.token),
        None => state(false, true).into_response(),
    }
}

pub(crate) fn routes(server: &Arc<server::Store>) -> Router {
    Router::new()
        .route("/access", get(read).put(set))
        .route("/access/login", post(login))
        .with_state(Arc::new(Access {
            server: Arc::clone(server),
            failures: Mutex::default(),
        }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn headers(cookie: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, HeaderValue::from_str(cookie).unwrap());
        headers
    }

    #[test]
    fn a_server_with_no_code_admits_every_request() {
        assert!(admits(None, "/api/devices", &HeaderMap::new()));
    }

    #[test]
    fn a_code_closes_the_api_but_not_the_page_or_the_login() {
        let code = Code::new("123456");
        let none = HeaderMap::new();
        assert!(!admits(Some(&code), "/api/devices", &none));
        assert!(admits(Some(&code), "/", &none));
        assert!(admits(Some(&code), "/assets/main.js", &none));
        assert!(admits(Some(&code), "/api/access", &none));
        assert!(admits(Some(&code), "/api/access/login", &none));
        let held = headers(&format!("theme=dark; {COOKIE}={}", code.token));
        assert!(admits(Some(&code), "/api/devices", &held));
    }

    #[test]
    fn a_new_code_makes_the_old_cookie_invalid() {
        let old = Code::new("123456");
        let new = Code::new("123456");
        let held = headers(&format!("{COOKIE}={}", old.token));
        assert!(!admits(Some(&new), "/api/devices", &held));
    }

    #[test]
    fn the_code_matches_only_itself() {
        let code = Code::new("042917");
        assert!(code.matches("042917"));
        assert!(!code.matches("042918"));
        assert!(!code.matches(""));
    }

    #[test]
    fn a_code_has_6_digits() {
        assert!(valid("000000"));
        assert!(!valid("12345"));
        assert!(!valid("1234567"));
        assert!(!valid("12a456"));
    }

    #[test]
    fn a_client_waits_after_5_wrong_codes() {
        let access = Access {
            server: Arc::new(server::Store::default()),
            failures: Mutex::default(),
        };
        let ip = IpAddr::from([192, 168, 1, 20]);
        for _ in 0..FREE_TRIES - 1 {
            access.failed(ip);
        }
        assert!(access.wait(ip).is_none());
        access.failed(ip);
        assert!(access.wait(ip).is_some());
        access.passed(ip);
        assert!(access.wait(ip).is_none());
    }
}
