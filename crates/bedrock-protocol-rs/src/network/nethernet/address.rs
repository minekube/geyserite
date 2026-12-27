//! Where a client is, and how this side learned it.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/AddressSource.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/AddressSource.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/SourcedAddress.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/SourcedAddress.java

use std::fmt;
use std::net::SocketAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressSource {
    /// The other end of the signaling connection.
    Signaling,
    /// Declared in a PROXY protocol header by a trusted proxy in front of signaling.
    SignalingProxyProtocol,
    /// Taken from X-Forwarded-For of a trusted proxy. That names no port, so it is the proxy's.
    SignalingForwardedFor,
    /// Where the first packet with a token of an external provider came from.
    NxsAdmission,
    /// The other end of the UDP path ICE selected.
    Ice,
    /// The same, declared by a PROXY protocol relay in front of the UDP port.
    IceProxyProtocol,
    /// The path runs through what the client says is its TURN relay, so this is that relay.
    Turn,
    /// Nothing said where the client is. An external provider that announces a player only passes on
    /// what their device claims.
    Unknown,
}

impl fmt::Display for AddressSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Signaling => "SIGNALING",
            Self::SignalingProxyProtocol => "SIGNALING_PROXY_PROTOCOL",
            Self::SignalingForwardedFor => "SIGNALING_FORWARDED_FOR",
            Self::NxsAdmission => "NXS_ADMISSION",
            Self::Ice => "ICE",
            Self::IceProxyProtocol => "ICE_PROXY_PROTOCOL",
            Self::Turn => "TURN",
            Self::Unknown => "UNKNOWN",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourcedAddress {
    pub address: SocketAddr,
    pub source: AddressSource,
    /// The proxy that spoke for the client.
    pub via: Option<SocketAddr>,
}

impl SourcedAddress {
    /// The wildcard, for a client nothing is known about.
    pub(in crate::network) fn unknown() -> Self {
        Self { address: ([0, 0, 0, 0], 0).into(), source: AddressSource::Unknown, via: None }
    }

    /// Where a client counts as being, from where it signaled and where its traffic comes from.
    pub(super) fn reported(signaled: Self, media: Self, prefer_proxied: bool) -> Self {
        // A TURN server only stands in for the client
        let stands_in = media.source == AddressSource::Turn && signaled.source != AddressSource::Unknown;
        if (prefer_proxied && signaled.via.is_some()) || stands_in {
            signaled
        } else {
            media
        }
    }

    /// Whether a path found later takes the place of this one. A client that offers its relay too often
    /// nominates that first, and a direct path a moment later.
    pub(super) fn gives_way_to(self, media: Self, behind_relays: bool) -> bool {
        self.source == AddressSource::Turn
            && (media.source == AddressSource::IceProxyProtocol
                || (media.source == AddressSource::Ice && !behind_relays))
    }
}

/// Ported from: org/cloudburstmc/netty/channel/nethernet/AddressClaimsTest.java
/// Ported from: org/cloudburstmc/netty/channel/nethernet/SelectedPairTest.java
#[cfg(test)]
mod tests {
    use super::*;

    fn at(port: u16, source: AddressSource) -> SourcedAddress {
        let proxied = matches!(source, AddressSource::SignalingProxyProtocol | AddressSource::SignalingForwardedFor);
        SourcedAddress {
            address: ([198, 51, 100, 1], port).into(),
            source,
            via: proxied.then(|| ([10, 0, 0, 1], 1).into()),
        }
    }

    #[test]
    fn traffic_says_where_a_client_is_unless_a_relay_stands_in_for_it() {
        let direct = at(1, AddressSource::Signaling);
        let proxied = at(2, AddressSource::SignalingProxyProtocol);
        let forwarded = at(3, AddressSource::SignalingForwardedFor);
        let [ice, relayed, turn] =
            [AddressSource::Ice, AddressSource::IceProxyProtocol, AddressSource::Turn].map(|source| at(4, source));
        for prefer_proxied in [false, true] {
            assert_eq!(SourcedAddress::reported(direct, ice, prefer_proxied), ice);
            assert_eq!(SourcedAddress::reported(direct, relayed, prefer_proxied), relayed);
            for signaled in [direct, proxied, forwarded] {
                assert_eq!(SourcedAddress::reported(signaled, turn, prefer_proxied), signaled);
            }
        }
        assert_eq!(SourcedAddress::reported(SourcedAddress::unknown(), turn, false), turn, "nothing better is known");
        for signaled in [proxied, forwarded] {
            assert_eq!(SourcedAddress::reported(signaled, ice, false), ice);
            assert_eq!(SourcedAddress::reported(signaled, ice, true), signaled);
            assert_eq!(SourcedAddress::reported(signaled, relayed, true), signaled);
        }
    }

    #[test]
    fn only_a_turn_relay_gives_way_and_only_to_the_client_itself() {
        use AddressSource::{Ice, IceProxyProtocol, Turn};
        for (taken, found, behind_relays, moves) in [
            (Turn, Ice, false, true),
            // That names a relay in front of this port, not the client
            (Turn, Ice, true, false),
            (Turn, IceProxyProtocol, true, true),
            (Turn, Turn, false, false),
            (Ice, Ice, false, false),
            (Ice, Turn, false, false),
            (IceProxyProtocol, Ice, false, false),
        ] {
            assert_eq!(at(1, taken).gives_way_to(at(2, found), behind_relays), moves, "{taken} to {found}");
        }
    }
}
