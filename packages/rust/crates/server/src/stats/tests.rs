#![allow(clippy::unwrap_used)]

use serde_json::json;

use super::*;

fn stats(dir: &std::path::Path, on: bool) -> Arc<Stats> {
    let server = Arc::new(server::Store::open(None).unwrap());
    server.update(|server| server.settings.stats = on).unwrap();
    Arc::new(Stats {
        queue: Mutex::new(Queue::default()),
        writing: Mutex::new(()),
        dirty: AtomicBool::new(false),
        scheduled: AtomicBool::new(false),
        path: Some(dir.join("stats.json")),
        uid: Arc::new(Uid::new(Some(dir.join("stats-id")))),
        server,
        url: Some("https://stats.invalid"),
        home: None,
    })
}

fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("govee-stats-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn report(events: &Value) -> Json<Report> {
    Json(
        serde_json::from_value(json!({ "ua": "Firefox", "shell": "browser", "events": events }))
            .unwrap(),
    )
}

#[test]
fn the_environment_can_stop_the_statistics() {
    assert!(!refused(None, None));
    assert!(refused(Some("off"), None));
    assert!(refused(Some(" 0 "), None));
    assert!(refused(Some("FALSE"), None));
    assert!(!refused(Some("on"), None));
    assert!(refused(None, Some("1")));
    assert!(!refused(None, Some("0")));
}

#[test]
fn a_fault_counts_once_per_message_and_names_its_line() {
    let mut faults = Faults {
        seen: BTreeSet::new(),
        waiting: Vec::new(),
    };
    note(
        &mut faults,
        "disk full",
        "/x/crates/server/src/library/mod.rs",
        12,
        5,
    );
    note(
        &mut faults,
        "disk full",
        "/x/crates/server/src/library/mod.rs",
        40,
        6,
    );
    note(&mut faults, "other", r"C:\x\server\src\store.rs", 3, 7);
    assert_eq!(faults.waiting.len(), 2);
    let first = faults.waiting.first().unwrap();
    assert!(first.sid.starts_with("run-"));
    let err = first.err.as_ref().unwrap();
    assert_eq!(err.src, Source::Server);
    assert_eq!(err.at.as_deref(), Some("src/library/mod.rs:12"));
    let last = faults.waiting.last().unwrap().err.as_ref().unwrap();
    assert_eq!(last.at.as_deref(), Some("src/store.rs:3"));
}

#[test]
fn the_web_ui_cannot_send_a_fault_of_the_server() {
    let event = |value: Value| serde_json::from_value::<Event>(value).unwrap();
    let error = event(json!({
        "sid": "a", "t": 1, "k": "error",
        "err": { "src": "server", "msg": "boom" }
    }));
    assert_eq!(from_ui(error).unwrap().err.unwrap().src, Source::Ui);
    assert!(from_ui(event(json!({ "sid": "a", "t": 1, "k": "error" }))).is_none());
    assert!(from_ui(event(json!({ "sid": "", "t": 1, "k": "view" }))).is_none());
    let view = event(json!({
        "sid": "a", "t": 1, "k": "view", "p": "/",
        "err": { "src": "ui", "msg": "x" }
    }));
    assert!(from_ui(view).unwrap().err.is_none());
}

async fn written(file: &std::path::Path) -> bool {
    tokio::time::sleep(save::DELAY).await;
    for _ in 0..100 {
        if file.exists() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    false
}

#[tokio::test(start_paused = true)]
async fn the_events_of_the_web_ui_enter_the_queue_and_its_file() {
    let dir = dir("record");
    let stats = stats(&dir, true);
    let events = json!([
        { "sid": "a", "t": now(), "k": "view", "p": "/", "lang": "fr" },
        { "sid": "a", "t": now(), "k": "error", "err": { "src": "ui", "msg": "at 10.1.2.3" } },
    ]);
    let answer = record(State(Arc::clone(&stats)), report(&events)).await;
    assert_eq!(answer, StatusCode::NO_CONTENT);
    let batch = stats.queue().batch().unwrap();
    assert_eq!(batch.client.ua.as_deref(), Some("Firefox"));
    assert_eq!(batch.events.len(), 2);
    assert_eq!(
        batch.events.last().unwrap().err.as_ref().unwrap().msg,
        "at <ip>"
    );
    assert!(written(&dir.join("stats.json")).await);
    let file = std::fs::read_to_string(dir.join("stats.json")).unwrap();
    assert_eq!(Queue::parse(&file).len(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

fn flush_one(stats: &Arc<Stats>) {
    save::register(stats);
    flush();
}

#[tokio::test(start_paused = true)]
async fn a_post_writes_the_file_once_after_the_delay() {
    let dir = dir("later");
    let stats = stats(&dir, true);
    let file = dir.join("stats.json");
    for n in 0..3 {
        let view = json!([{ "sid": "a", "t": now() + n, "k": "view", "p": "/" }]);
        record(State(Arc::clone(&stats)), report(&view)).await;
    }
    assert!(!file.exists());
    assert!(written(&file).await);
    assert_eq!(
        Queue::parse(&std::fs::read_to_string(&file).unwrap()).len(),
        3
    );
    assert!(!stats.dirty.load(std::sync::atomic::Ordering::Acquire));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_flush_at_the_stop_writes_a_dirty_queue() {
    let dir = dir("flush");
    let stats = stats(&dir, true);
    let view = json!([{ "sid": "a", "t": now(), "k": "view", "p": "/" }]);
    record(State(Arc::clone(&stats)), report(&view)).await;
    assert!(!dir.join("stats.json").exists());
    flush_one(&stats);
    let file = std::fs::read_to_string(dir.join("stats.json")).unwrap();
    assert_eq!(Queue::parse(&file).len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn the_switch_off_empties_the_queue_and_refuses_new_events() {
    let dir = dir("off");
    let stats = stats(&dir, true);
    let view = json!([{ "sid": "a", "t": now(), "k": "view", "p": "/" }]);
    record(State(Arc::clone(&stats)), report(&view)).await;
    flush_one(&stats);
    assert!(dir.join("stats.json").exists());
    stats.uid.get();
    assert!(dir.join("stats-id").exists());
    let answer = set(State(Arc::clone(&stats)), Json(json!({ "on": false }))).await;
    assert_eq!(answer.status(), StatusCode::OK);
    assert!(stats.queue().is_empty());
    assert!(!dir.join("stats.json").exists());
    assert!(!dir.join("stats-id").exists());
    record(State(Arc::clone(&stats)), report(&view)).await;
    assert!(stats.queue().is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

async fn endpoint_answering(code: u16) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let status = StatusCode::from_u16(code).unwrap();
    let app = Router::new().route("/v1/e", post(move || async move { status }));
    tokio::spawn(async move { axum::serve(listener, app).await });
    format!("http://{address}/v1/e")
}

#[tokio::test]
async fn the_answer_of_the_endpoint_decides_the_fate_of_the_batch() {
    let dir = dir("cycle");
    let http = send::client().unwrap();
    for (code, kept, wait) in [
        (204, 0, Some(EVERY)),
        (400, 0, Some(EVERY)),
        (413, 0, Some(EVERY)),
        (429, 1, None),
        (503, 1, None),
    ] {
        let stats = stats(&dir, true);
        let view = json!([{ "sid": "a", "t": now(), "k": "view", "p": "/" }]);
        record(State(Arc::clone(&stats)), report(&view)).await;
        let url = endpoint_answering(code).await;
        assert_eq!(stats.cycle(&http, &url).await, wait, "{code}");
        assert_eq!(stats.queue().len(), kept, "{code}");
    }
    let stats = stats(&dir, true);
    let view = json!([{ "sid": "a", "t": now(), "k": "view", "p": "/" }]);
    record(State(Arc::clone(&stats)), report(&view)).await;
    assert_eq!(stats.cycle(&http, "http://127.0.0.1:9/v1/e").await, None);
    assert_eq!(stats.queue().len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn each_event_leaves_with_the_uid_of_the_server() {
    let dir = dir("uid");
    let stats = stats(&dir, true);
    let events = json!([
        { "sid": "a", "uid": "from-the-page", "t": now(), "k": "view", "p": "/" },
        { "sid": "a", "t": now(), "k": "error", "err": { "src": "ui", "msg": "x" } },
    ]);
    record(State(Arc::clone(&stats)), report(&events)).await;
    let uid = stats.uid.get();
    let batch = stats.queue().batch().unwrap();
    let body: Value = serde_json::from_slice(&send::body(&batch, &uid, now())).unwrap();
    let sent = body.get("events").and_then(Value::as_array).unwrap();
    assert_eq!(sent.len(), 2);
    for event in sent {
        assert_eq!(event.get("uid").and_then(Value::as_str), Some(uid.as_str()));
        assert_eq!(event.get("sid").and_then(Value::as_str), Some("a"));
    }
    assert!(!stats.queue().text().contains("uid"));
    std::fs::remove_dir_all(&dir).unwrap();
}
