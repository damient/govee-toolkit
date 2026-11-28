//! `govee-toolkit-server` in this process, and a window on its address.
//! `docs/architecture.md` says why Tauri does not serve the page.

// No console window beside the app on Windows, in a release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(clippy::print_stderr)]

use std::net::{Ipv4Addr, TcpListener};
use std::path::PathBuf;

use govee_toolkit_server::{Options, Storage, WEB_DIR, Web};
use tauri::webview::{DownloadEvent, NewWindowResponse};
use tauri::{Url, WebviewUrl, WebviewWindowBuilder};

/// A fixed port keeps the origin, and with it the `localStorage` that paints
/// the theme before the first answer. A busy port falls back to a free one.
const PORT: u16 = 4090;

fn web() -> Web {
    if cfg!(debug_assertions) {
        Web::Dir(PathBuf::from(WEB_DIR))
    } else {
        Web::Embedded
    }
}

#[cfg(target_os = "macos")]
mod menu;

/// A link with `target="_blank"` opens in the system browser. The webview
/// opens no second window.
fn open_outside(url: &Url) {
    if !matches!(url.scheme(), "http" | "https") {
        return;
    }
    let opener = if cfg!(target_os = "windows") {
        "explorer"
    } else {
        "open"
    };
    if let Err(e) = std::process::Command::new(opener).arg(url.as_str()).spawn() {
        eprintln!("govee-toolkit-desktop: open {url}: {e}");
    }
}

fn main() {
    let result = tauri::Builder::default()
        .setup(|app| {
            #[cfg(target_os = "macos")]
            menu::install(app)?;

            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, PORT))
                .or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))?;
            let url = Url::parse(&format!("http://{}/", listener.local_addr()?))?;
            let origin = url.origin();

            let options = Options {
                web: web(),
                storage: Some(Storage::system()?),
                desktop: Some(app.package_info().version.to_string()),
            };
            tauri::async_runtime::spawn(async move {
                if let Err(e) = govee_toolkit_server::serve(listener, &options).await {
                    eprintln!("govee-toolkit-desktop: server: {e}");
                }
            });

            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("Govee Toolkit Studio")
                .inner_size(960.0, 720.0)
                .min_inner_size(400.0, 480.0)
                // The backup export of Settings, saved in the Downloads folder.
                .on_download(move |_, event| match event {
                    DownloadEvent::Requested { url, .. } => url.origin() == origin,
                    _ => true,
                })
                .on_new_window(|url, _| {
                    open_outside(&url);
                    NewWindowResponse::Deny
                })
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = result {
        eprintln!("govee-toolkit-desktop: {e}");
        std::process::exit(1);
    }
}
