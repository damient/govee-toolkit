//! The one UDP socket the transport reuses.
//!
//! The multicast `scan`, the commands to `<device>:4003` and the replies all
//! go through it: a fresh socket per command costs a syscall and a port on the
//! fast path (`docs/protocol/lan.md` 1). `scan` and `devStatus` answer on the
//! same port, so the receive loop dispatches on `msg.cmd`.

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, RwLock};

use socket2::{Domain, Protocol, Socket as Socket2, Type};
use tokio::net::UdpSocket;
use tokio::sync::watch;

use crate::codec::Mode;
use crate::lan::discovery::Endpoints;
use crate::transport::error::{Error, Result};

/// The largest datagram this protocol produces. A full-resolution segment frame
/// is a few hundred bytes base64'd into JSON, so 4 KiB leaves room to spare.
pub(crate) const MAX_DATAGRAM: usize = 4096;

#[derive(Debug)]
pub(crate) struct Socket {
    /// Hold a clone for one send or receive only: a clone kept longer keeps the
    /// port.
    inner: RwLock<Option<Arc<UdpSocket>>>,
    held_elsewhere: AtomicBool,
    closes: watch::Sender<()>,
}

/// A wait for the next [`Socket::close`].
pub(crate) struct Closed(watch::Receiver<()>);

impl Closed {
    pub(crate) async fn released(&mut self) -> Error {
        // The one failure is a dropped socket, which is released too.
        let _ = self.0.changed().await;
        Error::Released { mode: Mode::Lan }
    }
}

impl Socket {
    /// Bind the receive port and join the discovery group.
    pub(crate) fn bind(endpoints: &Endpoints) -> Result<Self> {
        let socket = Self {
            inner: RwLock::new(None),
            held_elsewhere: AtomicBool::new(false),
            closes: watch::Sender::new(()),
        };
        socket.reopen(endpoints)?;
        Ok(socket)
    }

    /// `true` if this call bound, `false` if the socket was open.
    pub(crate) fn reopen(&self, endpoints: &Endpoints) -> Result<bool> {
        let mut inner = self.inner.write().unwrap_or_else(PoisonError::into_inner);
        if inner.is_some() {
            return Ok(false);
        }
        self.held_elsewhere
            .store(held_elsewhere(endpoints.reply_bind), Ordering::Relaxed);
        *inner = Some(Arc::new(bind(endpoints)?));
        Ok(true)
    }

    pub(crate) fn is_open(&self) -> bool {
        self.inner.read().is_ok_and(|inner| inner.is_some())
    }

    fn open(&self) -> Result<Arc<UdpSocket>> {
        self.inner
            .read()
            .ok()
            .and_then(|inner| inner.clone())
            .ok_or(Error::Released { mode: Mode::Lan })
    }

    /// Take it before the request goes out. A closed socket is
    /// [`Error::Released`].
    pub(crate) fn closed(&self) -> Result<Closed> {
        // Subscribe before the check: a close between the two is in both.
        let closed = Closed(self.closes.subscribe());
        self.open()?;
        Ok(closed)
    }

    /// Until [`Socket::reopen`], every send and receive fails with
    /// [`Error::Released`]. Each [`Closed`] ends.
    pub(crate) fn close(&self) {
        self.inner
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        self.closes.send_replace(());
    }

    pub(crate) fn held_elsewhere(&self) -> bool {
        self.held_elsewhere.load(Ordering::Relaxed)
    }

    /// Where this socket is bound. Its port is where replies come back.
    pub(crate) fn local_addr(&self) -> Result<SocketAddr> {
        self.open()?
            .local_addr()
            .map_err(|e| Error::io("reading the local address", e))
    }

    /// Send one datagram.
    pub(crate) async fn send_to(&self, bytes: &[u8], addr: SocketAddr) -> Result<()> {
        self.open()?
            .send_to(bytes, addr)
            .await
            .map_err(|e| Error::io(format!("sending to {addr}"), e))?;
        Ok(())
    }

    /// Wait for one datagram.
    pub(crate) async fn recv_from(&self, buf: &mut [u8]) -> Result<(usize, SocketAddr)> {
        self.open()?
            .recv_from(buf)
            .await
            .map_err(|e| Error::io("receiving", e))
    }
}

/// Port 4002 is fixed by the protocol: the reuse options let a second process
/// bind it. Linux can give port 0 a port that a reuse socket holds.
fn bind(endpoints: &Endpoints) -> Result<UdpSocket> {
    let domain = Domain::for_address(endpoints.reply_bind);
    let socket = Socket2::new(domain, Type::DGRAM, Some(Protocol::UDP))
        .map_err(|e| Error::io("creating the UDP socket", e))?;

    if endpoints.reply_bind.port() != 0 {
        socket
            .set_reuse_address(true)
            .map_err(|e| Error::io("SO_REUSEADDR", e))?;
        #[cfg(all(unix, not(any(target_os = "solaris", target_os = "illumos"))))]
        socket
            .set_reuse_port(true)
            .map_err(|e| Error::io("SO_REUSEPORT", e))?;
    }

    socket
        .bind(&endpoints.reply_bind.into())
        .map_err(|e| Error::bind(endpoints.reply_bind, e))?;

    if let Some(group) = endpoints.multicast_group {
        // Replies are unicast. The join lets this host see the scan of another
        // client, which the simulator and a second SDK on this host need.
        if let Err(e) = socket.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED) {
            tracing::warn!(%group, error = %e, "could not join the discovery group; replies still arrive");
        }
        socket
            .set_multicast_loop_v4(true)
            .map_err(|e| Error::io("IP_MULTICAST_LOOP", e))?;
    }

    socket
        .set_nonblocking(true)
        .map_err(|e| Error::io("setting the socket non-blocking", e))?;

    UdpSocket::from_std(socket.into()).map_err(|e| Error::io("tokio socket", e))
}

/// A bind with no reuse option fails on a port that any socket holds. Windows
/// shares a port under other rules, so it gets no probe.
fn held_elsewhere(addr: SocketAddr) -> bool {
    if !cfg!(all(
        unix,
        not(any(target_os = "solaris", target_os = "illumos"))
    )) || addr.port() == 0
    {
        return false;
    }
    let Ok(probe) = Socket2::new(Domain::for_address(addr), Type::DGRAM, Some(Protocol::UDP))
    else {
        return false;
    };
    probe
        .bind(&addr.into())
        .is_err_and(|e| e.kind() == std::io::ErrorKind::AddrInUse)
}

/// One parsed reply, before it is attributed to a device.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Reply {
    /// Who sent it. For a `devStatus` answer this is the only correlation there
    /// is: the protocol carries no request id.
    pub(crate) from: SocketAddr,
    /// `msg.cmd`.
    pub(crate) cmd: String,
    /// `msg.data`.
    pub(crate) data: serde_json::Value,
}

/// Read a datagram into a [`Reply`].
///
/// Anything that is not the documented envelope is dropped: port 4002 is
/// shared, so a datagram that does not parse is not an error.
pub(crate) fn parse_reply(from: SocketAddr, bytes: &[u8]) -> Option<Reply> {
    let mut value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    let msg = value.get_mut("msg")?.as_object_mut()?;
    Some(Reply {
        from,
        cmd: msg.get("cmd")?.as_str()?.to_owned(),
        // Moved out, not cloned: the watcher and the event stream copy a status
        // payload enough already.
        data: msg.remove("data").unwrap_or(serde_json::Value::Null),
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

    use super::*;

    fn from() -> SocketAddr {
        SocketAddr::from(([192, 168, 1, 42], 4003))
    }

    #[test]
    fn reads_the_envelope() {
        let reply = parse_reply(from(), br#"{"msg":{"cmd":"devStatus","data":{"onOff":1}}}"#)
            .expect("a well-formed reply");
        assert_eq!(reply.cmd, "devStatus");
        assert_eq!(reply.data["onOff"], 1);
    }

    #[test]
    fn a_command_with_no_data_still_parses() {
        let reply = parse_reply(from(), br#"{"msg":{"cmd":"scan"}}"#).expect("cmd is enough");
        assert_eq!(reply.data, serde_json::Value::Null);
    }

    #[test]
    fn foreign_traffic_is_dropped_rather_than_an_error() {
        assert!(parse_reply(from(), b"not json at all").is_none());
        assert!(parse_reply(from(), br#"{"something":"else"}"#).is_none());
        assert!(parse_reply(from(), br#"{"msg":{"data":{}}}"#).is_none());
    }

    proptest::proptest! {
        /// Port 4002 is shared. Whatever else is on it, `parse_reply` either
        /// reads an envelope or drops the datagram — it never panics, and it
        /// never invents a `cmd`.
        #[test]
        fn arbitrary_bytes_are_read_or_dropped(bytes: Vec<u8>) {
            if let Some(reply) = parse_reply(from(), &bytes) {
                let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
                proptest::prop_assert_eq!(&reply.cmd, value["msg"]["cmd"].as_str().unwrap());
            }
        }

        /// The same, over datagrams shaped like the protocol's own envelope,
        /// so the generator reaches past the first `get`.
        #[test]
        fn arbitrary_envelopes_are_read_or_dropped(
            value in crate::transport::arbitrary::json()
        ) {
            let bytes = serde_json::to_vec(&value).unwrap();
            let _ = parse_reply(from(), &bytes);
        }
    }

    #[tokio::test]
    async fn binds_an_ephemeral_port_without_multicast() {
        let endpoints = Endpoints {
            reply_bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            multicast_group: None,
            ..Endpoints::default()
        };
        let socket = Socket::bind(&endpoints).expect("bind");
        assert_ne!(socket.local_addr().expect("local addr").port(), 0);
        assert!(!socket.held_elsewhere());
    }

    #[tokio::test]
    async fn an_ephemeral_port_is_not_shared() {
        let endpoints = Endpoints {
            reply_bind: SocketAddr::from((Ipv4Addr::LOCALHOST, 0)),
            multicast_group: None,
            ..Endpoints::default()
        };
        let socket = Socket::bind(&endpoints).expect("bind");
        let open = socket.open().expect("open");
        let options = socket2::SockRef::from(open.as_ref());
        assert!(!options.reuse_address().expect("SO_REUSEADDR"));
        #[cfg(all(unix, not(any(target_os = "solaris", target_os = "illumos"))))]
        assert!(!options.reuse_port().expect("SO_REUSEPORT"));
    }

    #[cfg(all(unix, not(any(target_os = "solaris", target_os = "illumos"))))]
    #[tokio::test]
    async fn a_second_socket_on_the_port_sees_the_first() {
        let port = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .and_then(|probe| probe.local_addr())
            .expect("a free port")
            .port();
        let shared = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let first = Socket::bind(&Endpoints {
            reply_bind: shared,
            multicast_group: None,
            ..Endpoints::default()
        })
        .expect("bind");
        let second = Socket::bind(&Endpoints {
            reply_bind: shared,
            multicast_group: None,
            ..Endpoints::default()
        })
        .expect("a shared port still binds");
        assert!(!first.held_elsewhere());
        assert!(second.held_elsewhere());
    }
}
