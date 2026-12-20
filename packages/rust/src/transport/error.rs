//! Errors a transport can return, whichever mode it serves.
//!
//! No substitution recovers any of these: the caller gets the answer, and
//! only the facade chooses another mode.

use std::net::SocketAddr;

use crate::codec::Mode;
use crate::transport::DeviceId;
use crate::transport::breaker::State;

/// Anything that can go wrong reaching a device.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// No device with this identity has been discovered, and none is cached.
    /// Not a reason to scan: that costs a round-trip on the send path.
    #[error("no known device `{id}`; it has not been discovered and is not in the cache")]
    UnknownDevice {
        /// The identity that was asked for.
        id: DeviceId,
    },

    /// The breaker refuses this mode for now, from state already known.
    #[error("{id}: `{mode}` is {state} and in cooldown; the command was not sent")]
    Unavailable {
        /// The device.
        id: DeviceId,
        /// The mode that is refused.
        mode: Mode,
        /// Why it is refused.
        state: State,
    },

    /// A command was sent and the device did not answer within the deadline.
    #[error("{id}: no answer from {endpoint} within {timeout_ms} ms")]
    Unreachable {
        /// The device.
        id: DeviceId,
        /// Where the command went, in the form the mode addresses a device: a
        /// socket address over `lan`, a Bluetooth address over `ble`.
        endpoint: String,
        /// How long it was given.
        timeout_ms: u64,
    },

    /// An encoded command does not serialize into a datagram. Unreachable for
    /// a value [`crate::codec`] built; it exists so no path must unwrap.
    #[error("{cmd}: the encoded command is not serializable: {reason}")]
    Serialize {
        /// The command.
        cmd: String,
        /// What serde reported.
        reason: String,
    },

    /// A transport option is outside the range the transport can honour.
    /// Refused, never moved to the nearest value it can serve.
    #[error("`{field}` is out of range: {reason}")]
    Option {
        /// The field, as it is named on the mode's options type.
        field: String,
        /// What the range is, and what was given.
        reason: String,
    },

    /// There is nothing to read: the command declares no `reply:` layout this
    /// mode could match, or the mode does not answer in frames at all.
    #[error("`{mode}`: {reason}")]
    NoReplyLayout {
        /// The mode that was asked.
        mode: Mode,
        /// Why nothing can be read.
        reason: String,
    },

    /// The mode's API answered, and the answer is a refusal.
    #[error("{endpoint}: the API answered {status}: {reason}")]
    Api {
        /// Where the request went.
        endpoint: String,
        /// The status it answered with, from the response or from the body.
        status: u16,
        /// What it said.
        reason: String,
    },

    /// The quota is spent. Nothing was sent, and the facade decides whether
    /// another mode is tried.
    #[error("`{mode}`: rate limited; {retry_after_ms} ms to wait")]
    RateLimited {
        /// The mode that is limited.
        mode: Mode,
        /// How long to wait. `0` where nothing said.
        retry_after_ms: u64,
    },

    /// The transport's receive loop is gone, so nothing can be sent or awaited.
    #[error("the transport has been shut down")]
    ShutDown,

    /// A close of the transport released the socket while this request used
    /// it. Nothing more was sent. A call on a transport that is still in use
    /// binds the socket again.
    #[error("`{mode}`: the transport was closed during this request")]
    Released {
        /// The mode whose transport was closed.
        mode: Mode,
    },

    /// The segment stream was closed, so it paints nothing more.
    #[error("this stream is closed")]
    StreamClosed,

    /// An adapter or socket operation failed.
    #[error("{context}: {source}")]
    Io {
        /// The operation that failed.
        context: String,
        /// The underlying failure.
        #[source]
        source: std::io::Error,
    },

    /// No Bluetooth adapter, a radio that is off, or a Bluetooth service of the
    /// system that does not answer. Nothing was sent.
    #[error("{context}: no Bluetooth radio is available: {source}")]
    NoRadio {
        /// The operation that failed.
        context: String,
        /// What the platform reported.
        #[source]
        source: std::io::Error,
    },

    /// The system forbids a bind to a fixed port: on Windows, a reserved range
    /// or a program that holds the port alone.
    #[error(
        "binding {addr}: the system forbids this port: {source}. On Windows, \
         `netsh int ipv4 show excludedportrange protocol=udp` lists the reserved ranges"
    )]
    PortForbidden {
        /// The address that was bound.
        addr: SocketAddr,
        /// The underlying failure.
        #[source]
        source: std::io::Error,
    },

    /// The on-disk device cache could not be read or written.
    #[error("device cache `{path}`: {reason}")]
    Cache {
        /// The file.
        path: String,
        /// What went wrong.
        reason: String,
    },
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// `ErrorKind` has no variant for EHOSTDOWN.
const EHOSTDOWN: i32 = if cfg!(windows) {
    10064
} else if cfg!(any(target_os = "linux", target_os = "android")) {
    112
} else {
    64
};

fn unreachable(source: &std::io::Error) -> bool {
    matches!(
        source.kind(),
        std::io::ErrorKind::HostUnreachable | std::io::ErrorKind::NetworkUnreachable
    )
}

impl Error {
    /// A stable, language-neutral identifier for this failure. One namespace
    /// with [`crate::codec::Error::code`].
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownDevice { .. } => "unknown_device",
            Self::Unavailable { .. } => "mode_unavailable",
            Self::Unreachable { .. } => "unreachable",
            Self::Serialize { .. } => "serialize",
            Self::Option { .. } => "out_of_range",
            Self::NoReplyLayout { .. } => "no_reply_layout",
            Self::Api { .. } => "api",
            Self::RateLimited { .. } => "rate_limited",
            Self::ShutDown => "shut_down",
            Self::Released { .. } => "released",
            Self::StreamClosed => "stream_closed",
            Self::Io { .. } => "io",
            Self::NoRadio { .. } => "no_radio",
            Self::PortForbidden { .. } => "port_forbidden",
            Self::Cache { .. } => "cache",
        }
    }

    /// The refusal a mode that answers JSON returns from `read`: a `reply:`
    /// layout describes bytes, and this wire carries none.
    #[cfg(any(feature = "lan", feature = "cloud"))]
    pub(crate) fn no_reply_layout(mode: Mode, command: &str) -> Self {
        Self::NoReplyLayout {
            mode,
            reason: format!(
                "`{command}` answers in JSON; a `reply:` layout describes bytes on a frame wire"
            ),
        }
    }

    /// The system finds no host at the address of the device. On a local
    /// network, an ARP request with no answer gives "No route to host" first,
    /// then "Host is down". With no route to the network: "Network is
    /// unreachable".
    pub(crate) fn no_host(&self) -> bool {
        let Self::Io { source, .. } = self else {
            return false;
        };
        unreachable(source) || source.raw_os_error() == Some(EHOSTDOWN)
    }

    /// macOS answers "No route to host" while the local network access is not
    /// given.
    #[cfg(any(feature = "lan", test))]
    pub(crate) fn refused_by_the_system(&self) -> bool {
        matches!(self, Self::Io { source, .. } if unreachable(source))
    }

    /// WSAEACCES (10013) of Windows reads as `PermissionDenied`.
    #[cfg(any(feature = "lan", test))]
    pub(crate) fn bind(addr: SocketAddr, source: std::io::Error) -> Self {
        if addr.port() != 0 && source.kind() == std::io::ErrorKind::PermissionDenied {
            Self::PortForbidden { addr, source }
        } else {
            Self::io(format!("binding {addr}"), source)
        }
    }

    #[cfg(any(feature = "lan", feature = "ble", test))]
    pub(crate) fn io(context: impl Into<String>, source: std::io::Error) -> Self {
        Self::Io {
            context: context.into(),
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_host_that_is_down_is_no_host() {
        let down = std::io::Error::from_raw_os_error(EHOSTDOWN);
        assert!(Error::io("sending", down).no_host());
        assert!(Error::io("sending", std::io::ErrorKind::HostUnreachable.into()).no_host());
        assert!(Error::io("sending", std::io::ErrorKind::NetworkUnreachable.into()).no_host());
        assert!(!Error::io("sending", std::io::ErrorKind::ConnectionRefused.into()).no_host());
    }

    #[test]
    fn no_route_to_host_is_a_refusal_of_the_system() {
        let refused = Error::io("sending", std::io::ErrorKind::HostUnreachable.into());
        let other = Error::io("sending", std::io::ErrorKind::ConnectionRefused.into());
        assert!(refused.refused_by_the_system());
        assert!(!other.refused_by_the_system());
    }

    #[test]
    fn a_fixed_port_that_the_system_refuses_is_forbidden() {
        let fixed: SocketAddr = ([0, 0, 0, 0], 4002).into();
        let any: SocketAddr = ([0, 0, 0, 0], 0).into();
        let denied = || std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(Error::bind(fixed, denied()).code(), "port_forbidden");
        assert_eq!(Error::bind(any, denied()).code(), "io");
        let in_use = std::io::Error::from(std::io::ErrorKind::AddrInUse);
        assert_eq!(Error::bind(fixed, in_use).code(), "io");
    }
}
