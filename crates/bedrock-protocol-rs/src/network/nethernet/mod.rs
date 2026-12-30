//! NetherNet, the transport of Bedrock 26.60 and later: WebRTC data channels, set up over HTTP.
//!
//! A client pings and joins over HTTP on the Bedrock TCP port ([`signaling`]). Every joined client
//! then talks to one shared UDP port ([`mux`]), where a task of its own runs its connection
//! ([`peer`]). Messages carry the same batches as RakNet, without the 0xFE frame ID and without
//! Bedrock encryption, since DTLS encrypts them already.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetConstants.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetConstants.java

mod address;
mod bind;
#[cfg(any(test, feature = "test-utils"))]
pub(super) mod client;
mod dtls;
mod endpoint;
mod framing;
mod identity;
mod listener;
mod mux;
mod names;
mod peer;
mod sdp;
mod signaling;
mod status;
mod stun;
#[cfg(test)]
pub(super) mod tests;
mod throttle;
mod tls;
mod transport;

pub use address::{AddressSource, SourcedAddress};
pub use endpoint::is_public;
pub use identity::{AnyToken, Claims, IdentityPublicKey, OperatorIdentity, TokenTrust};
pub use listener::{NetherNetConfig, NetherNetListener, WebRtcPort};
pub use peer::{JoinFailure, NetherNetStats};
pub use sctp_proto::TransportStats as SctpStats;
pub use signaling::ResponseHeaders;
pub use status::ServerStatus;
pub use stun::{Discovered, StunServers};
pub use tls::Https;

pub(super) use endpoint::{parse_ip, resolve_advertised, scope, HostPort, Scope};
pub(super) use identity::TransportIdentityBinding;
pub(super) use mux::{local_side, Datagram, UdpMux};
#[cfg(test)]
pub(super) use names::check;
pub(super) use names::hmac_sha1;
pub(super) use peer::{Joining, NetherNetChannel, Peer, Ticket};
pub(super) use sdp::{answer_from, endpoint_of, expanded, Offer};
pub(super) use stun::discover;
pub(super) use transport::{answering, Link, Parties, Wire};

pub(super) const RELIABLE_CHANNEL_LABEL: &str = "ReliableDataChannel";
pub(super) const UNRELIABLE_CHANNEL_LABEL: &str = "UnreliableDataChannel";

/// The largest SCTP message sent, which retail clients take at most, less the countdown byte.
const MAX_SEGMENT_PAYLOAD: usize = 10_000 - 1;
/// What the countdown byte can number.
const MAX_SEGMENTS: usize = 256;
/// The largest SCTP message this side takes, announced in the answer.
pub(super) const MAX_ADVERTISED_MESSAGE_SIZE: usize = 262_144;
/// The largest message put together from segments.
const MAX_RECEIVED_MESSAGE_SIZE: usize = 8 * 1024 * 1024;
/// How much may wait to be sent to one client before its connection is given up, and how much of it may wait
/// to be read. Java allows 64 MiB, which many slow clients at once could fill the memory with.
const MAX_QUEUED_BYTES: usize = 16 * 1024 * 1024;

/// Bytes a client can have sent that nobody has read before nothing more is taken from it. It has to send that
/// again later, as if it was lost. One more message always fits.
const MAX_UNREAD_BYTES: usize = 2 * 1024 * 1024;

/// How long a client may send more than is read.
const UNREAD_PATIENCE: std::time::Duration = std::time::Duration::from_secs(5);
