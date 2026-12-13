//! The WebSocket link to the relay. The server opens it, and opens it again
//! after a fault, with a delay that doubles up to [`DELAY_MAX`].

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rustls_platform_verifier::ConfigVerifierExt;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::ClientConfig;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;
use tokio_tungstenite::{WebSocketStream, client_async};

use super::guard::Limits;
use super::run::run;
use super::{Remote, Settings, Status};
use crate::inproc::Api;

const DELAY: Duration = Duration::from_secs(1);
const DELAY_MAX: Duration = Duration::from_secs(60);
const CONNECT: Duration = Duration::from_secs(10);
const HELLO: Duration = Duration::from_secs(10);
/// The relay sends a ping every 30 s: a link with no frame for this long is
/// dead.
const QUIET: Duration = Duration::from_secs(75);

/// The close codes of the relay.
const KEY_REFUSED: u16 = 4001;
const REPLACED: u16 = 4002;
const PROTOCOL: u16 = 4003;
const REVOKED: u16 = 4004;

enum End {
    /// The link stays closed until the settings change.
    Stop(Status),
    /// `true` when the link was open: the delay starts again from [`DELAY`].
    Retry(String, bool),
}

pub(super) async fn keep(remote: Arc<Remote>, generation: u64, settings: Settings, api: Api) {
    let mut delay = DELAY;
    loop {
        remote.set_status(generation, &Status::Connecting);
        match open(&remote, generation, &settings, &api).await {
            End::Stop(status) => {
                remote.set_status(generation, &status);
                return;
            }
            End::Retry(error, was_open) => {
                if was_open {
                    delay = DELAY;
                }
                remote.set_status(generation, &Status::Offline { error });
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(DELAY_MAX);
            }
        }
    }
}

fn retry(error: &dyn std::fmt::Display) -> End {
    End::Retry(error.to_string(), false)
}

async fn open(remote: &Arc<Remote>, generation: u64, settings: &Settings, api: &Api) -> End {
    let request = match settings.relay().into_client_request() {
        Ok(request) => request,
        Err(error) => {
            return End::Stop(Status::Rejected {
                error: error.to_string(),
            });
        }
    };
    let uri = request.uri().clone();
    let host = uri
        .host()
        .unwrap_or_default()
        .trim_matches(['[', ']'])
        .to_owned();
    let secure = uri.scheme_str() == Some("wss");
    let port = uri.port_u16().unwrap_or(if secure { 443 } else { 80 });
    let tcp = match timeout(CONNECT, TcpStream::connect((host.as_str(), port))).await {
        Ok(Ok(tcp)) => tcp,
        Ok(Err(error)) => return retry(&error),
        Err(_) => return retry(&"the relay did not answer"),
    };
    if !secure {
        return match client_async(request, tcp).await {
            Ok((ws, _)) => session(remote, generation, settings, api, ws).await,
            Err(error) => retry(&error),
        };
    }
    let tls = async {
        let config = tls_config()?;
        let name = ServerName::try_from(host.clone()).map_err(|e| e.to_string())?;
        let connector = TlsConnector::from(config);
        connector
            .connect(name, tcp)
            .await
            .map_err(|e| e.to_string())
    };
    let stream = match timeout(CONNECT, tls).await {
        Ok(Ok(stream)) => stream,
        Ok(Err(error)) => return retry(&error),
        Err(_) => return retry(&"the relay did not answer"),
    };
    match client_async(request, stream).await {
        Ok((ws, _)) => session(remote, generation, settings, api, ws).await,
        Err(error) => retry(&error),
    }
}

fn closed(frame: Option<&CloseFrame>, was_open: bool) -> End {
    let code = frame.map(|frame| u16::from(frame.code));
    let reason = frame
        .map(|frame| frame.reason.to_string())
        .unwrap_or_default();
    match code {
        Some(KEY_REFUSED | REVOKED) => End::Stop(Status::Refused),
        Some(REPLACED) => End::Stop(Status::Replaced),
        Some(PROTOCOL) => End::Stop(Status::Rejected { error: reason }),
        _ => End::Retry(
            format!("the relay closed the link {reason}")
                .trim()
                .to_owned(),
            was_open,
        ),
    }
}

#[derive(Debug, Deserialize)]
struct Incoming {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    action: Option<String>,
}

async fn session<S>(
    remote: &Arc<Remote>,
    generation: u64,
    settings: &Settings,
    api: &Api,
    mut ws: WebSocketStream<S>,
) -> End
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let Some((studio_id, key)) = settings.credentials() else {
        return End::Stop(Status::Off);
    };
    let hello = json!({
        "type": "hello",
        "studio_id": studio_id,
        "key": key,
        "version": env!("CARGO_PKG_VERSION"),
    });
    if let Err(error) = ws.send(Message::text(hello.to_string())).await {
        return retry(&error);
    }
    match timeout(HELLO, ws.next()).await {
        Ok(Some(Ok(Message::Text(text)))) if kind(text.as_str()) == "welcome" => {}
        Ok(Some(Ok(Message::Close(frame)))) => return closed(frame.as_ref(), false),
        Ok(Some(Err(error))) => return retry(&error),
        Err(_) => return retry(&"the relay did not welcome this server"),
        _ => return retry(&"the relay answered the hello with another message"),
    }
    remote.set_status(generation, &Status::Online);
    let (out, mut outgoing) = mpsc::unbounded_channel::<String>();
    loop {
        tokio::select! {
            message = timeout(QUIET, ws.next()) => match message {
                Err(_) => return End::Retry("the relay went quiet".to_owned(), true),
                Ok(None) => return End::Retry("the relay closed the link".to_owned(), true),
                Ok(Some(Err(error))) => return End::Retry(error.to_string(), true),
                Ok(Some(Ok(Message::Close(frame)))) => return closed(frame.as_ref(), true),
                Ok(Some(Ok(Message::Text(text)))) => dispatch(remote, api, text.as_str(), &out),
                Ok(Some(Ok(_))) => {}
            },
            Some(text) = outgoing.recv() => {
                if let Err(error) = ws.send(Message::text(text)).await {
                    return End::Retry(error.to_string(), true);
                }
            }
        }
    }
}

fn kind(text: &str) -> String {
    serde_json::from_str::<Incoming>(text)
        .map(|incoming| incoming.kind)
        .unwrap_or_default()
}

/// Each run goes on in a task of its own, so that a slow light holds no other
/// run.
fn dispatch(remote: &Arc<Remote>, api: &Api, text: &str, out: &mpsc::UnboundedSender<String>) {
    let Ok(Incoming {
        kind,
        id: Some(id),
        action: Some(action),
    }) = serde_json::from_str(text)
    else {
        return;
    };
    if kind != "run" {
        return;
    }
    let settings = remote.settings();
    let found = settings.action(&action).cloned();
    let all = Limits {
        single: settings.single,
        pause: settings.pause,
    };
    let (api, guard, out) = (api.clone(), remote.guard.clone(), out.clone());
    tokio::spawn(async move {
        let (progress, mut events) = mpsc::unbounded_channel::<Value>();
        let send = |kind: &str, data: Value| {
            out.send(json!({ "type": kind, "id": id, "data": data }).to_string())
                .ok();
        };
        let ending = run(&api, &guard, found, all, &progress);
        tokio::pin!(ending);
        let end = loop {
            tokio::select! {
                end = &mut ending => break end,
                Some(data) = events.recv() => send("event", data),
            }
        };
        while let Ok(data) = events.try_recv() {
            send("event", data);
        }
        send("end", end);
    });
}

/// Built once: on Linux, the build reads the trust store of the system. A
/// failed build is tried again at the next connection.
fn tls_config() -> Result<Arc<ClientConfig>, String> {
    static CONFIG: OnceLock<Arc<ClientConfig>> = OnceLock::new();
    if let Some(config) = CONFIG.get() {
        return Ok(Arc::clone(config));
    }
    let config = Arc::new(ClientConfig::with_platform_verifier().map_err(|e| e.to_string())?);
    Ok(Arc::clone(CONFIG.get_or_init(|| config)))
}
