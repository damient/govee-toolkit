//! `/api/backup` and `/api/backup/restore`.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use govee_toolkit_server::{Options, Storage, Web, router};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("govee-server-test-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn options(dir: &Path) -> Options {
    Options {
        web: Web::None,
        storage: Some(Storage::in_dir(dir)),
        ..Options::default()
    }
}

async fn call(options: &Options, request: Request<Body>) -> (StatusCode, Value) {
    let response = router(options).unwrap().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&body).unwrap())
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

fn send(method: &str, uri: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .unwrap()
}
const CONFIG: &str = "# my lights\ndevices:\n  \"AA:BB:CC:DD:EE:FF\":\n    name: desk\n";

async fn export(dir: &Path) -> Vec<u8> {
    let response = router(&options(dir))
        .unwrap()
        .oneshot(get("/api/backup"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let disposition = response.headers()[header::CONTENT_DISPOSITION]
        .to_str()
        .unwrap();
    assert_eq!(disposition, "attachment", "Studio names the file");
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/zip");
    response
        .into_body()
        .collect()
        .await
        .unwrap()
        .to_bytes()
        .to_vec()
}

/// The `backup.json` and the other files of a backup zip, by name.
fn unzip(bytes: &[u8]) -> (Value, BTreeMap<String, Vec<u8>>) {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut files = BTreeMap::new();
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).unwrap();
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut entry, &mut data).unwrap();
        files.insert(entry.name().unwrap().into_owned(), data);
    }
    let document = serde_json::from_slice(&files.remove("backup.json").unwrap()).unwrap();
    (document, files)
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in files {
        zip.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn upload(bytes: Vec<u8>) -> Request<Body> {
    Request::post("/api/backup")
        .header("content-type", "application/octet-stream")
        .body(Body::from(bytes))
        .unwrap()
}

/// Writes `files` under `dir`, folders included.
fn put_files(dir: &Path, files: &[(&str, &[u8])]) {
    for (name, data) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }
}

fn work_files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, found: &mut BTreeMap<String, Vec<u8>>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.file_name().unwrap().to_string_lossy().starts_with('.') {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, found);
            } else {
                let name = path.strip_prefix(root).unwrap().to_string_lossy();
                found.insert(name.replace('\\', "/"), std::fs::read(&path).unwrap());
            }
        }
    }
    let mut found = BTreeMap::new();
    let root = dir.join("Govee Studio");
    for part in ["tracks", "scenes", "effects"] {
        walk(&root, &root.join(part), &mut found);
    }
    found
}

const AUDIO: &[u8] = b"ID3-audio-bytes";

#[tokio::test]
async fn a_backup_restores_every_file_in_another_folder() {
    let from = folder("backup-from");
    std::fs::write(from.join("config.yaml"), CONFIG).unwrap();
    std::fs::write(from.join("credentials.env"), "GOVEE_API_KEY=a-key\n").unwrap();
    let theme = json!({ "theme": "auto", "advanced": true }).to_string();
    call(&options(&from), send("PUT", "/api/settings", &theme)).await;
    let rooms = json!({ "rooms": [{ "name": "Office", "devices": ["AA:BB:CC:DD:EE:FF"] }] });
    call(
        &options(&from),
        send("PUT", "/api/rooms", &rooms.to_string()),
    )
    .await;
    let grids = json!({ "version": "0.1.0", "grids": [] }).to_string();
    std::fs::write(from.join("pads.json"), &grids).unwrap();
    let work = [
        ("Govee Studio/tracks/song/audio.mp3", AUDIO),
        (
            "Govee Studio/tracks/song/scenes/storm.json",
            b"{}".as_slice(),
        ),
        ("Govee Studio/scenes/calm.json", b"{}".as_slice()),
        ("Govee Studio/effects/fire.luau", b"return {}".as_slice()),
        (
            "Govee Studio/effects/.fire.luau.1-0.tmp",
            b"half".as_slice(),
        ),
    ];
    put_files(&from, &work);

    let bytes = export(&from).await;
    let (document, files) = unzip(&bytes);
    assert_eq!(document["format"], "govee-toolkit-backup");
    assert_eq!(document["server"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(document["studio"]["version"], "0.1.0");
    assert_eq!(document["config"], CONFIG);
    assert_eq!(document["credentials"], json!({ "GOVEE_API_KEY": "a-key" }));
    assert_eq!(document["studio"]["settings"]["theme"], "auto");
    assert_eq!(document["rooms"]["rooms"][0]["name"], "Office");
    assert_eq!(document["pads"]["version"], "0.1.0");
    assert_eq!(document["basic_scenes"]["scenes"], json!([]));
    let names: Vec<_> = files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "work/effects/fire.luau",
            "work/scenes/calm.json",
            "work/tracks/song/audio.mp3",
            "work/tracks/song/scenes/storm.json",
        ],
        "a hidden file stays out"
    );

    let to = folder("backup-to");
    std::fs::write(to.join("config.yaml"), "defaults:\n  modes: [ble]\n").unwrap();
    put_files(&to, &[("Govee Studio/tracks/old/audio.mp3", b"old")]);
    let (status, answer) = call(&options(&to), upload(bytes.clone())).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        std::fs::read_to_string(to.join("config.yaml")).unwrap(),
        CONFIG
    );
    assert_eq!(
        std::fs::read_to_string(to.join("config.yaml.import.bak")).unwrap(),
        "defaults:\n  modes: [ble]\n"
    );
    let (_, rooms) = call(&options(&to), get("/api/rooms")).await;
    assert_eq!(rooms["rooms"][0]["devices"][0], "AA:BB:CC:DD:EE:FF");
    assert_eq!(
        work_files(&to),
        work_files(&from),
        "the work folder is the same"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(to.join("credentials.env"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let (again, files_again) = unzip(&export(&to).await);
    assert_eq!(again, document);
    assert_eq!(files_again, files);

    let (status, answer) = call(&options(&to), send("POST", "/api/backup/restore", "")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    let old = BTreeMap::from([("tracks/old/audio.mp3".to_owned(), b"old".to_vec())]);
    assert_eq!(
        work_files(&to),
        old,
        "the work folder from before comes back"
    );
    assert!(!to.join("Govee Studio/.import.bak").exists());
    assert!(!to.join("work.import.bak").exists());
    std::fs::remove_dir_all(&from).unwrap();
    std::fs::remove_dir_all(&to).unwrap();
}

#[tokio::test]
async fn a_zip_with_a_name_outside_the_work_folder_writes_nothing() {
    let dir = folder("backup-zip-invalid");
    let document = json!({ "format": "govee-toolkit-backup", "config": null, "studio": { "version": "0.1.0" }, "credentials": null }).to_string();
    let zips = [
        zip_of(&[("work/tracks/a.mp3", AUDIO)]),
        zip_of(&[("backup.json", document.as_bytes()), ("work/../x", AUDIO)]),
        zip_of(&[("backup.json", document.as_bytes()), ("config.yaml", AUDIO)]),
        zip_of(&[("backup.json", b"{}"), ("work/tracks/a.mp3", AUDIO)]),
        b"PK\x03\x04 not a zip".to_vec(),
    ];
    for bytes in zips {
        let (status, answer) = call(&options(&dir), upload(bytes)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{answer}");
        assert!(answer["error"].is_string());
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn an_import_keeps_the_work_folder_of_this_machine() {
    let dir = folder("backup-other-machine");
    let document = json!({
        "format": "govee-toolkit-backup",
        "server": { "version": "0.3.0", "settings": { "work_folder": "/home/pi/Govee Studio" } },
        "studio": { "version": "0.1.0" },
        "config": null,
        "credentials": null,
    })
    .to_string();
    let zip = zip_of(&[
        ("backup.json", document.as_bytes()),
        ("work/effects/fire.luau", b"return {}"),
    ]);
    let (status, answer) = call(&options(&dir), upload(zip)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert!(dir.join("Govee Studio/effects/fire.luau").is_file());
    let server = std::fs::read_to_string(dir.join("server.json")).unwrap();
    assert!(!server.contains("work_folder"), "{server}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_json_backup_keeps_the_work_folder() {
    let dir = folder("backup-json-work");
    put_files(&dir, &[("Govee Studio/effects/fire.luau", b"return {}")]);
    let document = json!({ "format": "govee-toolkit-backup", "config": null, "studio": { "version": "0.1.0" }, "credentials": null }).to_string();
    let (status, answer) = call(&options(&dir), send("POST", "/api/backup", &document)).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(work_files(&dir).len(), 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_backup_with_one_bad_part_writes_nothing() {
    let dir = folder("backup-invalid");
    let documents = [
        json!({ "format": "other", "version": 1, "config": null, "studio": { "version": "0.1.0" }, "credentials": null }),
        json!({ "format": "govee-toolkit-backup", "config": "defaults:\n  mode: [lan]\n", "studio": { "version": "0.1.0" }, "credentials": null }),
        json!({ "format": "govee-toolkit-backup", "config": null, "studio": { "version": "9.0.0" }, "credentials": null }),
        json!({ "format": "govee-toolkit-backup", "config": null, "studio": { "version": "0.1.0" }, "credentials": { "GOVEE_API_KEY": "a'b" } }),
    ];
    for document in documents {
        let text = document.to_string();
        let (status, answer) = call(&options(&dir), send("POST", "/api/backup", &text)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{document}");
        assert!(answer["error"].is_string());
    }
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn restore_puts_back_the_files_from_before_the_import() {
    let dir = folder("restore");
    std::fs::write(dir.join("config.yaml"), CONFIG).unwrap();
    let light = json!({ "theme": "light" }).to_string();
    call(&options(&dir), send("PUT", "/api/settings", &light)).await;
    std::fs::write(dir.join("config.yaml.bak"), "a copy of the user").unwrap();
    let (status, _) = call(&options(&dir), send("POST", "/api/backup/restore", "")).await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "a .bak of the user is not an import"
    );

    let document = json!({
        "format": "govee-toolkit-backup",
        "config": "defaults:\n  modes: [ble]\n",
        "studio": { "version": "0.1.0", "settings": { "theme": "auto" } },
        "credentials": { "GOVEE_API_KEY": "a-key" },
    })
    .to_string();
    let (status, _) = call(&options(&dir), send("POST", "/api/backup", &document)).await;
    assert_eq!(status, StatusCode::OK);
    assert!(dir.join("credentials.env").exists());

    let (status, answer) = call(&options(&dir), send("POST", "/api/backup/restore", "")).await;
    assert_eq!(status, StatusCode::OK, "{answer}");
    assert_eq!(
        std::fs::read_to_string(dir.join("config.yaml")).unwrap(),
        CONFIG
    );
    assert!(
        !dir.join("credentials.env").exists(),
        "there was no file before"
    );
    let (_, settings) = call(&options(&dir), get("/api/settings")).await;
    assert_eq!(settings["theme"], "light");
    let left: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.to_string_lossy().ends_with(".import.bak"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    assert!(
        dir.join("config.yaml.bak").exists(),
        "the copy of the user stays"
    );
    let (status, _) = call(&options(&dir), send("POST", "/api/backup/restore", "")).await;
    assert_eq!(status, StatusCode::CONFLICT);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[tokio::test]
async fn a_backup_from_a_newer_server_says_to_update() {
    let dir = folder("backup-newer");
    let document = json!({
        "format": "govee-toolkit-backup",
        "server": { "version": "99.0.0" },
        "rooms": [],
        "config": null,
        "studio": { "version": "0.1.0" },
        "credentials": null,
    })
    .to_string();
    let (status, answer) = call(&options(&dir), send("POST", "/api/backup", &document)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error = answer["error"].as_str().unwrap();
    assert!(
        error.contains("99.0.0") && error.contains("Update govee-server"),
        "{error}"
    );
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}
