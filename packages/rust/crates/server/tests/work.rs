//! The setting `work_folder`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use axum::http::StatusCode;
use serde_json::json;
use support::{app, call, folder};

#[tokio::test]
async fn the_work_folder_has_a_default_and_a_setting_replaces_it() {
    let dir = folder("work-setting");
    let (_, settings) = call(&app(&dir), "GET", "/api/settings", "").await;
    assert_eq!(settings["work_folder"], json!(dir.join("Govee Studio")));
    assert_eq!(
        settings["server"]["local"], true,
        "a request in process is local"
    );

    let other = dir.join("elsewhere");
    let change = json!({ "work_folder": other, "theme": "light" }).to_string();
    let (status, saved) = call(&app(&dir), "PUT", "/api/settings", &change).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["work_folder"], json!(other));
    let (_, read) = call(&app(&dir), "GET", "/api/settings", "").await;
    assert_eq!(read["work_folder"], json!(other));
    assert_eq!(read["theme"], "light");

    let (_, reset) = call(
        &app(&dir),
        "PUT",
        "/api/settings",
        r#"{"work_folder":null}"#,
    )
    .await;
    assert_eq!(reset["work_folder"], json!(dir.join("Govee Studio")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_relative_work_folder_is_refused() {
    let dir = folder("work-relative");
    let (status, _) = call(&app(&dir), "PUT", "/api/settings", r#"{"work_folder":"x"}"#).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    std::fs::remove_dir_all(&dir).unwrap();
}
