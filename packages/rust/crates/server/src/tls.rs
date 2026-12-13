//! The second listener, over HTTPS: `GOVEE_HTTPS_PORT` at build time. The
//! listener of `--listen` stays plain HTTP. The certificate is self-signed:
//! a browser warns once, and the user accepts it. `docs/server.md`, "Serve
//! HTTPS too".

use std::convert::Infallible;
use std::future::{Ready, ready};
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Router;
use axum::extract::ConnectInfo;
use axum::middleware::AddExtension;
use axum::serve::{IncomingStream, Listener};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::aws_lc_rs;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio_rustls::server::TlsStream;
use tower::{Layer, Service};

use crate::share;

/// A client that does not finish the handshake in this time loses the
/// connection.
const HANDSHAKE: Duration = Duration::from_secs(10);

/// The port of `GOVEE_HTTPS_PORT`, `None` when it is empty or not set.
///
/// # Errors
///
/// A value that is not a port from 1 to 65535.
pub(crate) fn port() -> io::Result<Option<u16>> {
    match option_env!("GOVEE_HTTPS_PORT") {
        None | Some("") => Ok(None),
        Some(value) => match value.parse::<u16>() {
            Ok(port) if port > 0 => Ok(Some(port)),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("GOVEE_HTTPS_PORT is {value:?}, not a port from 1 to 65535"),
            )),
        },
    }
}

/// The names that the certificate covers: this machine, its address on the
/// network and the host of `GOVEE_SHARE_URL`.
fn names(listen: IpAddr) -> Vec<String> {
    let mut names = vec![
        "localhost".to_owned(),
        "127.0.0.1".to_owned(),
        "::1".to_owned(),
    ];
    let lan = share::lan_ip().ok();
    let host = share::preset_url().and_then(|url| {
        let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
        let authority = rest.split('/').next().unwrap_or(rest);
        let host = authority
            .rsplit_once(':')
            .map_or(authority, |(host, _)| host);
        (!host.is_empty()).then(|| host.trim_matches(['[', ']']).to_owned())
    });
    let ips = [Some(listen).filter(|ip| !ip.is_unspecified()), lan];
    for name in ips
        .into_iter()
        .flatten()
        .map(|ip| ip.to_string())
        .chain(host)
    {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}

/// The certificate of `dir`, made again when the names that it covers
/// change: a new address on the network makes the browser warn once more.
fn certificate(
    dir: &Path,
    names: &[String],
) -> io::Result<(CertificateDer<'static>, PrivateKeyDer<'static>)> {
    let (cert, key, list) = (
        dir.join("cert.pem"),
        dir.join("key.pem"),
        dir.join("names.txt"),
    );
    let wanted = names.join("\n");
    if std::fs::read_to_string(&list).is_ok_and(|kept| kept == wanted)
        && let (Ok(cert), Ok(key)) = (
            CertificateDer::from_pem_file(&cert),
            PrivateKeyDer::from_pem_file(&key),
        )
    {
        return Ok((cert, key));
    }
    let made = rcgen::generate_simple_self_signed(names.to_vec()).map_err(invalid)?;
    std::fs::create_dir_all(dir)?;
    write_private(&key, made.signing_key.serialize_pem().as_bytes())?;
    std::fs::write(&cert, made.cert.pem())?;
    std::fs::write(&list, wanted)?;
    tracing::info!(names = ?names, "govee-server made a self-signed certificate");
    let key = PrivateKeyDer::from_pem_slice(made.signing_key.serialize_pem().as_bytes())
        .map_err(invalid)?;
    Ok((made.cert.der().clone(), key))
}

/// Only the owner reads the key.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(bytes)
}

fn acceptor(dir: &Path, listen: IpAddr) -> io::Result<TlsAcceptor> {
    let (cert, key) = certificate(dir, &names(listen))?;
    let mut config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(invalid)?
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .map_err(invalid)?;
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// Takes the connections that finished their handshake. A slow handshake
/// does not hold the next connection.
pub(crate) struct TlsListener {
    ready: mpsc::Receiver<(TlsStream<TcpStream>, SocketAddr)>,
    local: SocketAddr,
    task: AbortHandle,
}

impl TlsListener {
    /// Binds `port` on the address of `listen`, with the certificate of
    /// `dir`.
    pub(crate) async fn bind(dir: &Path, listen: IpAddr, port: u16) -> io::Result<Self> {
        let acceptor = acceptor(dir, listen)?;
        let listener = TcpListener::bind((listen, port)).await?;
        let local = listener.local_addr()?;
        let (send, ready) = mpsc::channel(64);
        let task = tokio::spawn(async move {
            loop {
                let Ok((tcp, peer)) = listener.accept().await else {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                };
                let (acceptor, send) = (acceptor.clone(), send.clone());
                tokio::spawn(async move {
                    if let Ok(Ok(tls)) = tokio::time::timeout(HANDSHAKE, acceptor.accept(tcp)).await
                    {
                        let _ = send.send((tls, peer)).await;
                    }
                });
            }
        })
        .abort_handle();
        Ok(Self { ready, local, task })
    }
}

impl Drop for TlsListener {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Listener for TlsListener {
    type Io = TlsStream<TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        match self.ready.recv().await {
            Some(accepted) => accepted,
            None => std::future::pending().await,
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        Ok(self.local)
    }
}

/// The router of each connection, with the peer as `ConnectInfo`: axum
/// gives it for a plain `TcpListener` alone.
#[derive(Clone)]
pub(crate) struct WithPeer(pub(crate) Router);

impl Service<IncomingStream<'_, TlsListener>> for WithPeer {
    type Response = AddExtension<Router, ConnectInfo<SocketAddr>>;
    type Error = Infallible;
    type Future = Ready<Result<Self::Response, Infallible>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), Infallible>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, incoming: IncomingStream<'_, TlsListener>) -> Self::Future {
        let peer = ConnectInfo(*incoming.remote_addr());
        ready(Ok(axum::Extension(peer).layer(self.0.clone())))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_certificate_is_kept_until_its_names_change() {
        let dir = std::env::temp_dir().join(format!("govee-tls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let one = vec!["localhost".to_owned(), "10.0.0.2".to_owned()];
        let (first, _) = certificate(&dir, &one).unwrap();
        let (again, _) = certificate(&dir, &one).unwrap();
        assert_eq!(first, again);
        let two = vec!["localhost".to_owned(), "10.0.0.3".to_owned()];
        let (other, _) = certificate(&dir, &two).unwrap();
        assert_ne!(first, other);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
