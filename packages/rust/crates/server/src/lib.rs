//! The local HTTP server of Studio. The routes are under `/api`, and any
//! other path is a file of the web UI.

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Weak};

mod access;
mod apply;
#[cfg(feature = "ble")]
mod arp;
mod autopilot;
mod backup;
mod basic_scenes;
#[cfg(feature = "capture")]
pub mod capture;
mod catalog;
mod change;
mod compat;
mod control;
mod devices;
mod dreamview;
mod entries;
mod events;
mod facts;
mod fade;
mod fault;
mod inproc;
mod library;
mod looks;
mod music;
#[cfg(feature = "ble")]
mod nearby;
mod pads;
mod player;
mod presets;
#[cfg(feature = "ble")]
mod rejoin;
mod remote;
mod reset;
mod restore;
mod rooms;
#[cfg(feature = "ble")]
mod same;
mod scene_list;
mod server;
mod settings;
#[cfg(feature = "ble")]
mod setup;
mod share;
mod shown;
mod signals;
pub mod stage;
mod stages;
mod stats;
mod storage;
mod store;
mod studio;
mod sync;
mod tls;
mod web;
mod wifi;
mod work;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router, middleware};

pub(crate) use crate::dreamview::Capture;
pub use crate::signals::{Awake, Welcomed};
pub use crate::stats::flush;
pub use crate::storage::{Storage, Trash};

/// An answer 500 enters the statistics of the server: `stats/mod.rs`.
#[track_caller]
pub(crate) fn refuse(status: StatusCode, error: &str) -> Response {
    if status == StatusCode::INTERNAL_SERVER_ERROR {
        stats::fault(error, std::panic::Location::caller());
    }
    (status, Json(serde_json::json!({ "error": error }))).into_response()
}

/// A walk that a light did not take. The code is the one of a transport
/// `Unreachable`, so a client explains both the same way.
pub(crate) fn unanswered(error: &str) -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(serde_json::json!({ "error": error, "code": "unreachable" })),
    )
        .into_response()
}

#[track_caller]
pub(crate) fn refuse_io(error: &io::Error) -> Response {
    let status = if error.kind() == io::ErrorKind::InvalidData {
        StatusCode::CONFLICT
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    };
    refuse(status, &error.to_string())
}

/// Loopback only. On the network, `access.rs` asks for the code.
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
    /// Signals while an Autopilot program runs.
    pub awake: Awake,
}

/// `None` opens the adapter of the system at the first request.
#[cfg(feature = "ble")]
type SetupBle = Option<govee_toolkit::ble::Transport>;
#[cfg(not(feature = "ble"))]
type SetupBle = Option<std::convert::Infallible>;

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
/// `InvalidData` when a JSON file of the settings does not parse, or the read
/// error.
pub fn router(options: &Options) -> io::Result<Router> {
    Ok(routes(options, None, hardware, None, Capture::system())?.0)
}

fn stage(
    folder: &Arc<work::Folder>,
    sdk: &Arc<devices::Sdk>,
    rooms: &Arc<rooms::Store>,
    stages: &Arc<stages::Store>,
    events: &events::Events,
    server: &Arc<server::Store>,
    engine: Arc<dyn player::Engine>,
) -> (Router, Arc<library::Library>, Arc<player::Players>) {
    let library = Arc::new(library::Library::new(
        Arc::clone(folder),
        Arc::clone(rooms),
        Arc::clone(sdk),
    ));
    let players = Arc::new(player::Players::new(
        engine,
        events.clone(),
        Arc::clone(rooms),
    ));
    let held: Weak<player::Players> = Arc::downgrade(&players);
    library.hold(held);
    let sources = player::Sources {
        players: Arc::clone(&players),
        library: Arc::clone(&library),
        rooms: Arc::clone(rooms),
        stages: Arc::clone(stages),
        server: Arc::clone(server),
    };
    let routes = stages::routes(Arc::clone(stages), Arc::clone(rooms), Arc::clone(sdk))
        .merge(library::routes(Arc::clone(&library)))
        .merge(player::routes(sources));
    (routes, library, players)
}

fn hardware(sdk: &Arc<devices::Sdk>) -> Arc<dyn player::Engine> {
    let outputs = Arc::new(player::Hardware {
        sdk: Arc::clone(sdk),
    });
    Arc::new(player::Stage { outputs })
}

/// [`router`], with a simulated `ble` transport for the setup routes.
///
/// # Errors
///
/// As for [`router`].
#[cfg(feature = "ble")]
pub fn router_with_ble(
    options: &Options,
    ble: govee_toolkit::ble::Transport,
) -> io::Result<Router> {
    Ok(routes(options, None, hardware, Some(ble), Capture::system())?.0)
}

type Routes = (
    Router,
    Arc<share::Share>,
    Arc<remote::Remote>,
    Arc<autopilot::Autopilot>,
);

fn routes(
    options: &Options,
    listen: Option<SocketAddr>,
    engine: impl FnOnce(&Arc<devices::Sdk>) -> Arc<dyn player::Engine>,
    ble: SetupBle,
    capture: Capture,
) -> io::Result<Routes> {
    let storage = options.storage.clone();
    let store = Arc::new(studio::Store::open(storage.as_ref().map(Storage::studio))?);
    let server_path = storage.as_ref().map(Storage::server);
    let server = Arc::new(server::Store::open(server_path.clone())?);
    server::migrate(&store, &server, server_path.as_deref())?;
    let rooms = Arc::new(rooms::Store::open(storage.as_ref().map(Storage::rooms))?);
    let stages = Arc::new(stages::Store::open(storage.as_ref().map(Storage::stages))?);
    let presets = Arc::new(presets::Store::open(
        storage.as_ref().map(Storage::presets),
    )?);
    let basic = Arc::new(basic_scenes::Store::open(
        storage.as_ref().map(Storage::basic_scenes),
    )?);
    let pads = Arc::new(pads::open(storage.as_ref())?);
    let folder = Arc::new(work::Folder::new(storage.clone(), Arc::clone(&server)));
    let sdk = Arc::new(devices::Sdk::new(storage.clone(), Arc::clone(&rooms)));
    let engine = engine(&sdk);
    let share = Arc::new(share::Share::new(listen, Arc::clone(&server)));
    let events = events::Events::new();
    let remote = Arc::new(remote::Remote::new(
        Arc::clone(&server),
        events.clone(),
        listen.is_some(),
    ));
    let autopilot = autopilot::engine(storage.as_ref(), &server, &rooms, &events, options)?;
    let dreamview_settings = Arc::new(dreamview::Store::open(
        storage.as_ref().map(Storage::dreamview),
    )?);
    let backup = Arc::new(backup::Backup {
        storage,
        store: Arc::clone(&store),
        server: Arc::clone(&server),
        share: Arc::clone(&share),
        sdk: Arc::clone(&sdk),
        rooms: Arc::clone(&rooms),
        stages: Arc::clone(&stages),
        presets: Arc::clone(&presets),
        remote: Arc::clone(&remote),
        autopilot: autopilot.store(),
        dreamview: Arc::clone(&dreamview_settings),
        basic: Arc::clone(&basic),
        pads: Arc::clone(&pads),
        folder: Arc::clone(&folder),
    });
    let (stage, library, players) = stage(&folder, &sdk, &rooms, &stages, &events, &server, engine);
    let links = Arc::new(rooms::Links {
        rooms: Arc::clone(&rooms),
        stages: Arc::clone(&stages),
        library,
        players: Arc::clone(&players),
        autopilot: Arc::clone(&autopilot),
        basic: Arc::clone(&basic),
        pads: Arc::clone(&pads),
    });
    let dreamview = dreamview_of(capture, dreamview_settings, &events, &links, &sdk);
    let api = Router::new()
        .route("/devices", get(devices::list).put(entries::put))
        .route("/devices/{id}/identify", post(devices::identify))
        .route("/devices/{id}/status", get(control::status))
        .route(
            "/devices/{id}/scenes",
            get(scene_list::list).layer(Extension(Arc::new(scene_list::Fetches::default()))),
        )
        .route("/devices/{id}/scenes/{code}/icon", get(scene_list::icon))
        .route("/apply", apply::route(&server, &players))
        .route("/scan", get(devices::scan))
        .with_state(Arc::clone(&sdk))
        .merge(share::routes(&share))
        .merge(rooms::routes(links))
        .merge(stage.layer(middleware::from_fn_with_state(
            Arc::clone(&autopilot),
            autopilot::watch,
        )))
        .merge(looks::looks(presets, basic, pads, &share))
        .route(
            "/welcomed",
            post(Welcomed::signal).layer(Extension(options.welcomed.clone())),
        )
        .merge(wifi_routes(ble, &sdk, &server))
        .merge(catalog::routes(&sdk, &server, listen.is_some()))
        .merge(settings::routes(options, &folder, &server, store))
        .merge(stats::routes(&server, options, listen.is_some()))
        .merge(remote::routes(Arc::clone(&remote)))
        .merge(backup::routes(backup))
        .merge(access::routes(&server))
        .merge(autopilot::routes(Arc::clone(&autopilot)))
        .merge(dreamview::routes(Arc::clone(&dreamview)))
        .layer(middleware::from_fn_with_state(dreamview, dreamview::guard))
        .layer(middleware::from_fn_with_state(
            events.clone(),
            events::watch,
        ))
        .route("/events", get(events::stream).with_state(events.clone()))
        .layer(Extension(events));
    let app = web::with_web(Router::new().nest("/api", api), &options.web).layer(
        middleware::from_fn_with_state(Arc::clone(&share), share::guard),
    );
    share.set_app(app.clone());
    remote.set_app(app.clone());
    Ok((app, share, remote, autopilot))
}

fn dreamview_of(
    capture: Capture,
    settings: Arc<dreamview::Store>,
    events: &events::Events,
    links: &rooms::Links,
    sdk: &Arc<devices::Sdk>,
) -> Arc<dreamview::DreamView> {
    let rig = capture.rig.unwrap_or_else(|| {
        Arc::new(dreamview::Hardware {
            sdk: Arc::clone(sdk),
        })
    });
    Arc::new(dreamview::DreamView::new(dreamview::Parts {
        settings,
        sources: capture.sources,
        rig,
        events: events.clone(),
        context: dreamview::Context {
            rooms: Arc::clone(&links.rooms),
            stages: Arc::clone(&links.stages),
            sdk: Arc::clone(sdk),
        },
        players: Arc::clone(&links.players),
        autopilot: Arc::clone(&links.autopilot),
    }))
}

fn wifi_routes(ble: SetupBle, sdk: &Arc<devices::Sdk>, store: &Arc<server::Store>) -> Router {
    Router::new()
        .route("/wifi", get(wifi::get).put(wifi::put).delete(wifi::delete))
        .with_state(Arc::clone(store))
        .merge(setup_routes(ble, sdk, store))
}

#[cfg(feature = "ble")]
fn setup_routes(ble: SetupBle, sdk: &Arc<devices::Sdk>, store: &Arc<server::Store>) -> Router {
    let setup = setup::Setup::new(Arc::clone(sdk), Arc::clone(store), ble);
    Router::new()
        .route("/scan/ble", get(setup::scan))
        .route("/scan/ble/added", get(rejoin::added))
        .route("/scan/lan/{id}", get(rejoin::wait))
        .route("/provision/{endpoint}", post(setup::provision))
        .route("/ble/{endpoint}/identify", post(nearby::identify))
        .with_state(Arc::new(setup))
}

#[cfg(not(feature = "ble"))]
fn setup_routes(_: SetupBle, _: &Arc<devices::Sdk>, _: &Arc<server::Store>) -> Router {
    Router::new()
}

/// Serve on `listener` until the future is dropped, inside a Tokio runtime.
///
/// # Errors
///
/// As for [`router`], or the listener error.
pub async fn serve(listener: std::net::TcpListener, options: &Options) -> io::Result<()> {
    let (app, share, remote, autopilot) = routes(
        options,
        Some(listener.local_addr()?),
        hardware,
        None,
        Capture::system(),
    )?;
    share.restore();
    remote.restart();
    autopilot.launch(app.clone());
    if let Some(port) = tls::port()? {
        let dir = options.storage.as_ref().map(Storage::tls).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "HTTPS keeps its certificate in the configuration folder: this server has none",
            )
        })?;
        let https = tls::TlsListener::bind(&dir, listener.local_addr()?.ip(), port).await?;
        tracing::info!(address = %axum::serve::Listener::local_addr(&https)?, "govee-server serves HTTPS too");
        tokio::spawn(axum::serve(https, tls::WithPeer(app.clone())).into_future());
    }
    listener.set_nonblocking(true)?;
    let service = app.into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(tokio::net::TcpListener::from_std(listener)?, service).await
}
