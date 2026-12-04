//! The local HTTP server of Studio. The routes are under `/api`, and any
//! other path is a file of the web UI.

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

mod apply;
#[cfg(feature = "ble")]
mod arp;
mod backup;
mod compat;
mod control;
mod devices;
mod drawings;
mod entries;
mod events;
mod fault;
mod presets;
mod reset;
mod rooms;
mod settings;
#[cfg(feature = "ble")]
mod setup;
mod share;
mod storage;
mod store;
mod studio;
mod web;
mod wifi;

use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router, middleware};
use tower_http::services::ServeDir;

pub use crate::storage::Storage;

pub(crate) fn refuse(status: StatusCode, error: &str) -> Response {
    (status, Json(serde_json::json!({ "error": error }))).into_response()
}

pub(crate) fn refuse_io(error: &io::Error) -> Response {
    let status = if error.kind() == io::ErrorKind::InvalidData {
        StatusCode::CONFLICT
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    refuse(status, &error.to_string())
}

/// Loopback only: the API carries no authentication.
pub const DEFAULT_LISTEN: &str = "127.0.0.1:4080";

/// The directory that this build embeds. [`Web::Dir`] can serve it.
pub const WEB_DIR: &str = env!("GOVEE_SERVER_WEB_DIR");

/// What the server serves beside the API.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Where the web UI comes from.
    pub web: Web,
    /// `None` keeps the settings in memory, and `/api/backup` answers 404.
    pub storage: Option<Storage>,
    /// The version of the desktop app, `None` for `govee-server`.
    pub desktop: Option<String>,
    /// Signals when Studio is past its welcome.
    pub welcomed: Welcomed,
}

/// The `ble` transport of the setup routes. `None` starts one on the adapter
/// of the system at the first request.
#[cfg(feature = "ble")]
type SetupBle = Option<govee_toolkit::ble::Transport>;
#[cfg(not(feature = "ble"))]
type SetupBle = Option<std::convert::Infallible>;

/// Studio is past its welcome: `POST /api/welcomed`. The desktop app waits
/// for it before it shows the menu bar icon.
#[derive(Debug, Clone, Default)]
pub struct Welcomed(Arc<tokio::sync::watch::Sender<bool>>);

impl Welcomed {
    /// Returns at once when the signal came before the call.
    pub async fn wait(&self) {
        // The sender lives in `self`, so the wait cannot fail.
        let _ = self.0.subscribe().wait_for(|done| *done).await;
    }

    // An axum handler is async.
    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)]
    async fn signal(Extension(welcomed): Extension<Self>) -> Json<serde_json::Value> {
        welcomed.0.send_replace(true);
        Json(serde_json::json!({ "welcomed": true }))
    }
}

/// The source of the web UI.
#[derive(Debug, Clone, Default)]
pub enum Web {
    /// The binary's copy. Without one, a path outside `/api` answers 404.
    #[default]
    Embedded,
    /// The files of a directory, read on each request.
    Dir(PathBuf),
    /// No web UI: the API alone.
    None,
}

/// `/api/share` cannot open the network here: only [`serve`] knows the port.
///
/// # Errors
///
/// `InvalidData` when `studio.json`, `rooms.json` or `presets.json` does not
/// parse, or the read error.
pub fn router(options: &Options) -> io::Result<Router> {
    Ok(routes(options, None, None)?.0)
}

/// [`router`], with the setup routes on `ble` in place of the adapter of the
/// system: a simulated one, for a test.
///
/// # Errors
///
/// As for [`router`].
#[cfg(feature = "ble")]
pub fn router_with_ble(
    options: &Options,
    ble: govee_toolkit::ble::Transport,
) -> io::Result<Router> {
    Ok(routes(options, None, Some(ble))?.0)
}

fn routes(
    options: &Options,
    listen: Option<SocketAddr>,
    ble: SetupBle,
) -> io::Result<(Router, Arc<share::Share>)> {
    let storage = options.storage.clone();
    let store = Arc::new(studio::Store::open(storage.as_ref().map(Storage::studio))?);
    let rooms = Arc::new(rooms::Store::open(storage.as_ref().map(Storage::rooms))?);
    let presets = Arc::new(presets::Store::open(
        storage.as_ref().map(Storage::presets),
    )?);
    let sdk = Arc::new(devices::Sdk::new(storage.clone(), Arc::clone(&rooms)));
    let share = Arc::new(share::Share::new(listen, Arc::clone(&store)));
    let backup = Arc::new(backup::Backup {
        storage,
        store: Arc::clone(&store),
        share: Arc::clone(&share),
        sdk: Arc::clone(&sdk),
        rooms: Arc::clone(&rooms),
        presets: Arc::clone(&presets),
    });
    let events = events::Events::new();
    let api = Router::new()
        .route("/devices", get(devices::list).put(entries::put))
        .route("/devices/{id}/identify", post(devices::identify))
        .route("/devices/{id}/status", get(control::status))
        .route("/apply", post(apply::apply))
        .route("/scan", get(devices::scan))
        .with_state(Arc::clone(&sdk))
        .merge(
            Router::new()
                .route("/share", get(share::get).post(share::set))
                .with_state(Arc::clone(&share)),
        )
        .merge(
            Router::new()
                .route("/rooms", get(rooms::get).put(rooms::put))
                .with_state(rooms),
        )
        .merge(
            Router::new()
                .route("/presets", get(presets::get).post(presets::add))
                .route(
                    "/presets/{id}",
                    put(presets::replace).delete(presets::remove),
                )
                .with_state(presets),
        )
        .route(
            "/welcomed",
            post(Welcomed::signal).layer(Extension(options.welcomed.clone())),
        )
        .merge(
            Router::new()
                .route("/wifi", get(wifi::get).put(wifi::put).delete(wifi::delete))
                .with_state(Arc::clone(&store)),
        )
        .merge(setup_routes(ble, &sdk, &store))
        .merge(
            Router::new()
                .route("/settings", get(settings::get).put(settings::put))
                .layer(Extension(settings::Desktop(options.desktop.clone())))
                .with_state(store),
        )
        .merge(
            Router::new()
                .route("/backup", get(backup::export).post(backup::import))
                .route(
                    "/backup/restore",
                    get(backup::restorable).post(backup::restore),
                )
                .route("/reset", post(reset::reset))
                .with_state(backup),
        )
        .layer(middleware::from_fn_with_state(
            events.clone(),
            events::watch,
        ))
        .route("/events", get(events::stream).with_state(events.clone()))
        .layer(Extension(events));
    let mut app = Router::new().nest("/api", api);
    match &options.web {
        Web::Embedded => {
            app = app
                .fallback(|uri: Uri, headers: HeaderMap| async move {
                    web::respond(web::ASSETS, &uri, &headers)
                })
                .layer(middleware::map_request(web::to_index));
        }
        Web::Dir(dir) => {
            app = app
                .fallback_service(ServeDir::new(dir))
                .layer(middleware::map_request(web::to_index));
        }
        Web::None => {}
    }
    let app = app.layer(middleware::from_fn_with_state(
        Arc::clone(&share),
        share::guard,
    ));
    share.set_app(app.clone());
    Ok((app, share))
}

#[cfg(feature = "ble")]
fn setup_routes(ble: SetupBle, sdk: &Arc<devices::Sdk>, store: &Arc<studio::Store>) -> Router {
    let setup = setup::Setup::new(Arc::clone(sdk), Arc::clone(store), ble);
    Router::new()
        .route("/scan/ble", get(setup::scan))
        .route("/provision/{endpoint}", post(setup::provision))
        .with_state(Arc::new(setup))
}

#[cfg(not(feature = "ble"))]
fn setup_routes(_: SetupBle, _: &Arc<devices::Sdk>, _: &Arc<studio::Store>) -> Router {
    Router::new()
}

/// Serve on `listener` until the future is dropped, inside a Tokio runtime.
///
/// # Errors
///
/// As for [`router`], or the listener error.
pub async fn serve(listener: std::net::TcpListener, options: &Options) -> io::Result<()> {
    let (app, share) = routes(options, Some(listener.local_addr()?), None)?;
    share.restore();
    listener.set_nonblocking(true)?;
    let service = app.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(tokio::net::TcpListener::from_std(listener)?, service).await
}
