//! `GET /api/backup?content=` and an import of some groups.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod backup_support;

use std::collections::BTreeMap;

use axum::http::StatusCode;
use backup_support::*;
use serde_json::{Value, json};

#[tokio::test]
async fn an_import_writes_the_groups_of_the_file_and_keeps_the_others() {
    let from = folder("backup-part-from");
    std::fs::write(from.join("config.yaml"), CONFIG).unwrap();
    std::fs::write(from.join("credentials.env"), "GOVEE_API_KEY=a-key\n").unwrap();
    let dark = json!({ "theme": "dark" }).to_string();
    call(&options(&from), send("PUT", "/api/settings", &dark)).await;
    put_files(&from, &[("Govee Studio/effects/fire.luau", b"return {}")]);

    let bytes = export_at(&from, "/api/backup?content=settings,stage").await;
    let (document, files) = unzip(&bytes);
    assert_eq!(document["content"], json!(["settings", "stage"]));
    assert_eq!(document["studio"]["settings"]["theme"], "dark");
    assert_eq!(document["config"], Value::Null, "the devices stay out");
    assert_eq!(
        document["credentials"],
        Value::Null,
        "the API key stays out"
    );
    assert!(document.get("rooms").is_none());
    assert_eq!(files.keys().collect::<Vec<_>>(), ["work/effects/fire.luau"]);

    let (status, _) = call(&options(&from), get("/api/backup?content=")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = call(&options(&from), get("/api/backup?content=lamps")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let to = folder("backup-part-to");
    std::fs::write(to.join("config.yaml"), "defaults:\n  modes: [ble]\n").unwrap();
    let rooms = json!({ "rooms": [{ "name": "Office", "devices": [] }] });
    call(&options(&to), send("PUT", "/api/rooms", &rooms.to_string())).await;
    let light = json!({ "theme": "light" }).to_string();
    call(&options(&to), send("PUT", "/api/settings", &light)).await;
    put_files(&to, &[("Govee Studio/tracks/old/audio.mp3", b"old")]);
    let (status, answer) = call(&options(&to), upload(bytes)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (_, settings) = call(&options(&to), get("/api/settings")).await;
    assert_eq!(settings["theme"], "dark");
    assert_eq!(
        std::fs::read_to_string(to.join("config.yaml")).unwrap(),
        "defaults:\n  modes: [ble]\n"
    );
    assert!(!to.join("credentials.env").exists());
    let (_, rooms) = call(&options(&to), get("/api/rooms")).await;
    assert_eq!(rooms["rooms"][0]["name"], "Office");
    let both = BTreeMap::from([
        ("effects/fire.luau".to_owned(), b"return {}".to_vec()),
        ("tracks/old/audio.mp3".to_owned(), b"old".to_vec()),
    ]);
    assert_eq!(work_files(&to), both, "the tracks of this machine stay");

    let (status, answer) = call(&options(&to), send("POST", "/api/backup/restore", "")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let (_, settings) = call(&options(&to), get("/api/settings")).await;
    assert_eq!(settings["theme"], "light");
    let (_, rooms) = call(&options(&to), get("/api/rooms")).await;
    assert_eq!(
        rooms["rooms"][0]["name"], "Office",
        "a restore keeps what the import kept"
    );
    let old = BTreeMap::from([("tracks/old/audio.mp3".to_owned(), b"old".to_vec())]);
    assert_eq!(work_files(&to), old);
    std::fs::remove_dir_all(&from).unwrap();
    std::fs::remove_dir_all(&to).unwrap();
}
