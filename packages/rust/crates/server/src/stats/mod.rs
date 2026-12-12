//! `/api/stats`: the anonymous statistics of Studio (`docs/stats.md`).
//!
//! The web UI posts its events here. The server keeps them in a queue on
//! disk, and a task sends them in batches. Nothing here runs on the `lan`
//! send path: a fault of the server enters the queue only on an answer 500.

mod clean;
mod queue;
mod send;

use std::collections::BTreeSet;
use std::panic::Location;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};

use self::queue::{Client, Event, Fault, Kind, Queue, Source};
use self::send::Verdict;
use crate::share::Local;
use crate::storage::{self, Storage};
use crate::{Options, refuse, server};

/// The base URL of the endpoint, in a release build only: `cargo run` and
/// `npm run dev` build in debug and send nothing. `GOVEE_STATS_URL` at
/// compile time replaces it, and an empty value turns it off.
const URL: Option<&str> = match option_env!("GOVEE_STATS_URL") {
    Some(url) => Some(url),
    None if cfg!(debug_assertions) => None,
    None => Some("https://sts.gvetk.com"),
};
/// `off` stops the statistics for the run, as `DO_NOT_TRACK=1` does.
const SWITCH: &str = "GOVEE_STATS";
/// The first send waits for the start of the server to settle.
const FIRST: Duration = Duration::from_secs(20);
const EVERY: Duration = Duration::from_secs(120);
/// The pause between two batches of a long queue.
const NEXT: Duration = Duration::from_secs(1);
/// A post of the web UI carries this many events at most.
const POST_MAX: usize = 50;
/// The faults that wait for the task, and the messages of the run.
const FAULTS_MAX: usize = 50;
const SEEN_MAX: usize = 500;

/// The base URL, when this build sends and the environment allows it.
fn endpoint() -> Option<&'static str> {
    static OFF: OnceLock<bool> = OnceLock::new();
    let off = *OFF.get_or_init(|| {
        refused(
            std::env::var(SWITCH).ok().as_deref(),
            std::env::var("DO_NOT_TRACK").ok().as_deref(),
        )
    });
    URL.filter(|url| !off && !url.is_empty())
}

fn refused(switch: Option<&str>, dnt: Option<&str>) -> bool {
    let off = switch.is_some_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "false" | "no"
        )
    });
    off || dnt.is_some_and(|value| matches!(value.trim(), "1" | "true"))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// The `sid` of the faults of this run of the server.
fn run_sid() -> &'static str {
    static SID: OnceLock<String> = OnceLock::new();
    SID.get_or_init(|| {
        use std::hash::BuildHasher;
        let seed = std::collections::hash_map::RandomState::new().hash_one(now());
        format!("run-{seed:016x}")
    })
}

#[derive(Debug)]
struct Faults {
    seen: BTreeSet<String>,
    waiting: Vec<Event>,
}

static FAULTS: Mutex<Faults> = Mutex::new(Faults {
    seen: BTreeSet::new(),
    waiting: Vec::new(),
});

/// Records a fault of the server once per message and run. `at` is the
/// line that answered it.
pub(crate) fn fault(message: &str, at: &Location<'_>) {
    if endpoint().is_some() {
        let mut faults = FAULTS.lock().unwrap_or_else(PoisonError::into_inner);
        note(&mut faults, message, at.file(), at.line(), now());
    }
}

fn note(faults: &mut Faults, message: &str, file: &str, line: u32, t: u64) {
    if faults.waiting.len() >= FAULTS_MAX
        || faults.seen.len() >= SEEN_MAX
        || !faults.seen.insert(message.to_owned())
    {
        return;
    }
    let file = file.replace('\\', "/");
    let file = file
        .rfind("src/")
        .map_or(file.as_str(), |start| file.get(start..).unwrap_or_default());
    faults.waiting.push(Event {
        sid: run_sid().to_owned(),
        t,
        k: Kind::Error,
        p: None,
        lang: None,
        err: Some(Fault {
            src: Source::Server,
            msg: message.to_owned(),
            stack: None,
            at: Some(format!("{file}:{line}")),
        }),
    });
}

fn take_faults() -> Vec<Event> {
    std::mem::take(
        &mut FAULTS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .waiting,
    )
}

#[derive(Debug)]
pub(crate) struct Stats {
    queue: Mutex<Queue>,
    /// Two writes of the file go in order.
    writing: Mutex<()>,
    path: Option<PathBuf>,
    server: Arc<server::Store>,
    url: Option<&'static str>,
    home: Option<String>,
}

impl Stats {
    fn new(server: Arc<server::Store>, storage: Option<&Storage>) -> Self {
        let url = endpoint();
        let path = storage.map(|storage| storage.dir.join("stats.json"));
        let on = url.is_some() && server.get().settings.stats;
        let queue = match &path {
            Some(path) if on => storage::read(path)
                .ok()
                .flatten()
                .map(|text| Queue::parse(&text)),
            Some(path) => {
                storage::remove(path).ok();
                None
            }
            None => None,
        };
        Self {
            queue: Mutex::new(queue.unwrap_or_default()),
            writing: Mutex::new(()),
            path,
            server,
            url,
            home: dirs::home_dir().map(|home| home.to_string_lossy().into_owned()),
        }
    }

    fn on(&self) -> bool {
        self.url.is_some() && self.server.get().settings.stats
    }

    fn queue(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, client: &Client, events: Vec<Event>) {
        let now = now();
        let mut queue = self.queue();
        for event in events {
            queue.push(client.clone(), event.cleaned(self.home.as_deref()), now);
        }
    }

    /// Writes the queue, or deletes the file of an empty queue. A failed
    /// write keeps the queue in memory.
    async fn save(self: &Arc<Self>) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let stats = Arc::clone(self);
        let written = storage::blocking(move || {
            let _order = stats.writing.lock().unwrap_or_else(PoisonError::into_inner);
            let text = {
                let queue = stats.queue();
                (!queue.is_empty()).then(|| queue.text())
            };
            storage::put(&path, text.as_deref(), true, false)
        });
        if let Err(error) = written.await {
            tracing::debug!("stats: write failed: {error}");
        }
    }

    /// Sends one batch. The answer is the wait before the next cycle.
    async fn cycle(self: &Arc<Self>, http: &reqwest::Client, url: &str) -> Option<Duration> {
        let faults = take_faults();
        if !self.on() {
            return Some(EVERY);
        }
        let changed = !faults.is_empty() || self.queue().prune(now());
        self.add(&Client::default(), faults);
        if changed {
            self.save().await;
        }
        let Some(batch) = self.queue().batch() else {
            return Some(EVERY);
        };
        match send::send(http, url, send::body(&batch, now())).await {
            Verdict::Later => None,
            Verdict::Sent | Verdict::Refused => {
                self.queue().remove(&batch);
                self.save().await;
                Some(if self.queue().is_empty() { EVERY } else { NEXT })
            }
        }
    }
}

async fn run(stats: Arc<Stats>, base: &'static str) {
    let http = match send::client() {
        Ok(http) => http,
        Err(error) => {
            tracing::debug!("stats: no HTTP client: {error}");
            return;
        }
    };
    let url = format!("{}/v1/e", base.trim_end_matches('/'));
    let mut failures = 0;
    tokio::time::sleep(FIRST).await;
    loop {
        let wait = if let Some(wait) = stats.cycle(&http, &url).await {
            failures = 0;
            wait
        } else {
            failures += 1;
            send::backoff(failures)
        };
        tokio::time::sleep(wait).await;
    }
}

/// `send` starts the task that sends the queue.
pub(crate) fn routes(server: &Arc<server::Store>, options: &Options, send: bool) -> Router {
    let stats = Arc::new(Stats::new(Arc::clone(server), options.storage.as_ref()));
    if let (true, Some(base)) = (send, stats.url) {
        tokio::spawn(run(Arc::clone(&stats), base));
    }
    Router::new()
        .route("/stats", get(status).put(set))
        .route("/stats/events", post(record))
        .with_state(stats)
}

fn state(stats: &Stats) -> Value {
    json!({ "on": stats.server.get().settings.stats, "sending": stats.url.is_some() })
}

async fn status(State(stats): State<Arc<Stats>>) -> Json<Value> {
    Json(state(&stats))
}

async fn set(
    State(stats): State<Arc<Stats>>,
    Extension(local): Extension<Local>,
    Json(body): Json<Value>,
) -> Response {
    if !local.0 {
        return refuse(
            StatusCode::FORBIDDEN,
            "only this computer can switch the statistics",
        );
    }
    let Some(on) = body.get("on").and_then(Value::as_bool) else {
        return refuse(StatusCode::BAD_REQUEST, "expected { \"on\": true | false }");
    };
    let store = Arc::clone(&stats.server);
    let saved = storage::blocking(move || store.update(|server| server.settings.stats = on));
    if let Err(error) = saved.await {
        return refuse(StatusCode::INTERNAL_SERVER_ERROR, &error.to_string());
    }
    if !on {
        take_faults();
        stats.queue().clear();
        stats.save().await;
    }
    Json(state(&stats)).into_response()
}

/// The body of `POST /api/stats/events`.
#[derive(Debug, Deserialize)]
struct Report {
    #[serde(flatten)]
    client: Client,
    events: Vec<Event>,
}

/// Answers 204 whether the events enter the queue or not.
async fn record(State(stats): State<Arc<Stats>>, Json(report): Json<Report>) -> StatusCode {
    if !stats.on() {
        return StatusCode::NO_CONTENT;
    }
    let events: Vec<Event> = report
        .events
        .into_iter()
        .take(POST_MAX)
        .filter_map(from_ui)
        .collect();
    if !events.is_empty() {
        stats.add(&report.client, events);
        stats.save().await;
    }
    StatusCode::NO_CONTENT
}

/// The web UI cannot speak for the server, and an error needs its fault.
fn from_ui(mut event: Event) -> Option<Event> {
    if event.sid.is_empty() || event.t == 0 {
        return None;
    }
    match (event.k, &mut event.err) {
        (Kind::Error, Some(err)) => err.src = Source::Ui,
        (Kind::Error, None) => return None,
        (_, err) => *err = None,
    }
    Some(event)
}

#[cfg(test)]
mod tests;
