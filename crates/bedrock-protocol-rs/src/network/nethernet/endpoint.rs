//! Reads and judges addresses without looking anything up, except where it says so.
//!
//! Ported from: org/cloudburstmc/netty/util/nethernet/EndpointAddress.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/util/nethernet/EndpointAddress.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/AdvertisedAddresses.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/AdvertisedAddresses.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/HostPort.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/signaling/HostPort.java

use std::fmt;
use std::io;
use std::net::{IpAddr, SocketAddr};

use tracing::info;

use crate::network::ConnectionError;

/// The most endpoints announced.
const MAX_ENDPOINTS: usize = 32;

/// Where an address sits, per the IANA special-purpose registries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::network) enum Scope {
    /// Globally reachable unicast.
    Public,
    /// Reachable from the same network or overlay: RFC 1918, carrier grade NAT, unique local.
    Private,
    /// This host only.
    Loopback,
    /// Special purpose, documentation, or otherwise no use to a peer.
    Unusable,
}

pub(in crate::network) fn scope(address: IpAddr) -> Scope {
    match address {
        IpAddr::V4(address) => match address.octets() {
            [10, ..] | [172, 16..=31, ..] | [192, 168, ..] | [100, 64..=127, ..] => Scope::Private,
            [127, ..] => Scope::Loopback,
            // The PCP and TURN anycast addresses, which a peer can reach
            [192, 0, 0, 9 | 10] => Scope::Public,
            [0 | 224..=255, ..]
            | [169, 254, ..]
            | [203, 0, 113, _]
            | [198, 18 | 19, ..]
            | [198, 51, 100, _]
            | [192, 88, 99, _]
            | [192, 0, 0 | 2, _] => Scope::Unusable,
            _ => Scope::Public,
        },
        IpAddr::V6(address) => match address.segments() {
            [0xfc00..=0xfdff, ..] => Scope::Private,
            _ if address.is_loopback() => Scope::Loopback,
            // Global unicast is 2000::/3 alone, less 6to4, the protocol block and the two doc ranges
            [0x2002 | 0..=0x1fff | 0x4000..=0xffff, ..] | [0x2001, 0..=0x1ff | 0xdb8, ..] | [0x3fff, 0..=0xfff, ..] => {
                Scope::Unusable
            }
            _ => Scope::Public,
        },
    }
}

/// Whether an address is on the internet, and not on this machine, in its network, or otherwise special.
pub fn is_public(address: IpAddr) -> bool {
    scope(address.to_canonical()) == Scope::Public
}

/// Whether an address is worth publishing to a peer elsewhere.
pub(super) fn advertisable(address: IpAddr) -> bool {
    matches!(scope(address), Scope::Public | Scope::Private)
}

/// Reads an IP literal, never a name. An IPv4-mapped IPv6 address becomes the IPv4 one.
pub(in crate::network) fn parse_ip(value: &str) -> Option<IpAddr> {
    value.parse().ok().map(|address: IpAddr| address.to_canonical())
}

/// Reads `IPv4:port` or `[IPv6]:port`, or a bare IP literal, bracketed or not, as port 0.
pub(super) fn parse_endpoint(value: &str) -> Option<SocketAddr> {
    if let Some(address) = parse_ip(value) {
        return Some(SocketAddr::new(address, 0));
    }
    let (host, port) = match value.strip_prefix('[') {
        Some(bracketed) => bracketed.split_once(']')?,
        None => {
            let (host, _) = value.split_once(':')?;
            (host, &value[host.len()..])
        }
    };
    let port = match port {
        "" => 0,
        port => parse_port(port.strip_prefix(':')?)?,
    };
    Some(SocketAddr::new(parse_ip(host)?, port))
}

fn parse_port(value: &str) -> Option<u16> {
    let digits = (1..=5).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_digit());
    value.parse().ok().filter(|port| digits && *port != 0)
}

/// A host as written, by name or as an address, with its port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::network) struct HostPort {
    host: String,
    port: u16,
}

impl From<SocketAddr> for HostPort {
    fn from(endpoint: SocketAddr) -> Self {
        Self { host: endpoint.ip().to_string(), port: endpoint.port() }
    }
}

impl HostPort {
    /// Takes a name or an address, without brackets.
    pub fn new(host: &str, port: u16) -> Option<Self> {
        let allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':');
        let valid = (1..=253).contains(&host.len()) && host.bytes().all(allowed) && port != 0;
        valid.then(|| Self { host: host.to_owned(), port })
    }

    /// Reads `host`, `host:port`, `[IPv6]` or `[IPv6]:port`, and nothing else.
    pub fn parse(value: &str, default_port: u16) -> Option<Self> {
        let (host, port) = match value.strip_prefix('[') {
            Some(bracketed) => {
                let (host, rest) = bracketed.split_once(']')?;
                let port = if rest.is_empty() { None } else { Some(rest.strip_prefix(':')?) };
                (host.parse::<std::net::Ipv6Addr>().ok()?.to_string(), port)
            }
            None => match value.split_once(':') {
                Some((host, port)) => (host.to_owned(), Some(port)),
                None => (value.to_owned(), None),
            },
        };
        let allowed = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-');
        if host.is_empty() || host.len() > 255 || !(value.starts_with('[') || host.bytes().all(allowed)) {
            return None;
        }
        let port = port.map_or(Some(default_port), parse_port)?;
        Some(Self { host, port })
    }

    /// Whether this has to be looked up. All numeric is an address, if maybe a broken one.
    pub fn is_name(&self) -> bool {
        parse_ip(&self.host).is_none() && !self.host.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    }

    /// Every address the host has.
    pub async fn look_up(&self) -> io::Result<Vec<SocketAddr>> {
        let found = tokio::net::lookup_host((self.host.as_str(), self.port)).await?;
        Ok(found.map(|endpoint| SocketAddr::new(endpoint.ip().to_canonical(), endpoint.port())).collect())
    }
}

impl fmt::Display for HostPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.host.contains(':') {
            write!(f, "[{}]:{}", self.host, self.port)
        } else {
            write!(f, "{}:{}", self.host, self.port)
        }
    }
}

/// Reads the advertised addresses as operators write them and looks host names up once.
///
/// An entry without a port gets port 0, which an answer announces on the port ICE uses.
pub(in crate::network) async fn resolve_advertised(values: &[String]) -> Result<Vec<SocketAddr>, ConnectionError> {
    let mut resolved = Vec::new();
    for value in values.iter().map(|value| value.trim()) {
        if value.is_empty() {
            continue;
        }
        let found = match parse_endpoint(value) {
            Some(literal) => vec![literal],
            None => look_up(value).await?,
        };
        for endpoint in found {
            if scope(endpoint.ip()) == Scope::Unusable {
                return Err(ConnectionError::InvalidAddress(format!(
                    "Advertised address {} is special purpose, no player can reach it",
                    endpoint.ip()
                )));
            }
            if !resolved.contains(&endpoint) {
                resolved.push(endpoint);
            }
        }
    }
    if resolved.len() > MAX_ENDPOINTS {
        return Err(ConnectionError::InvalidAddress(format!(
            "At most {MAX_ENDPOINTS} advertised addresses, got {}",
            resolved.len()
        )));
    }
    Ok(resolved)
}

async fn look_up(value: &str) -> Result<Vec<SocketAddr>, ConnectionError> {
    let Some(name) = HostPort::parse(value, 0).filter(HostPort::is_name) else {
        return Err(ConnectionError::InvalidAddress(format!(
            "Invalid advertised address {value}, expected an IP or host name, optionally with a port"
        )));
    };
    let found = name.look_up().await.map_err(|error| {
        ConnectionError::InvalidAddress(format!("Could not resolve advertised address {}: {error}", name.host))
    })?;
    let addresses: Vec<String> = found.iter().map(|endpoint| endpoint.ip().to_string()).collect();
    info!("Advertised address {} resolves to {}", name.host, addresses.join(", "));
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn judges_addresses_as_java_does() {
        for (address, expected) in [
            ("93.184.216.34", Scope::Public),
            ("192.0.0.9", Scope::Public),
            ("100.63.255.254", Scope::Public),
            ("100.128.0.1", Scope::Public),
            ("2606:4700:4700::1111", Scope::Public),
            ("10.0.2.2", Scope::Private),
            ("172.31.0.1", Scope::Private),
            ("192.168.1.5", Scope::Private),
            ("100.64.0.1", Scope::Private),
            ("fd7a:115c:a1e0::1", Scope::Private),
            ("127.0.0.1", Scope::Loopback),
            ("::1", Scope::Loopback),
            ("0.0.0.0", Scope::Unusable),
            ("192.0.0.8", Scope::Unusable),
            ("192.0.2.1", Scope::Unusable),
            ("198.18.0.1", Scope::Unusable),
            ("198.51.100.1", Scope::Unusable),
            ("203.0.113.9", Scope::Unusable),
            ("224.0.0.1", Scope::Unusable),
            ("169.254.3.4", Scope::Unusable),
            ("fe80::1", Scope::Unusable),
            ("fe00::1", Scope::Unusable),
            ("::", Scope::Unusable),
            ("2002::1", Scope::Unusable),
            ("2001:db8::1", Scope::Unusable),
            ("2001:1ff::1", Scope::Unusable),
            ("2001:200::1", Scope::Public),
            ("3fff:fff::1", Scope::Unusable),
            ("3fff:1000::1", Scope::Public),
        ] {
            assert_eq!(scope(address.parse().unwrap()), expected, "{address}");
        }
        // An address in one of the other kind is still the same place
        let is_public = |address: &str| is_public(address.parse().unwrap());
        assert!(is_public("::ffff:93.184.216.34"));
        assert!(["::ffff:127.0.0.1", "::ffff:10.0.0.1", "::ffff:169.254.169.254"].iter().all(|it| !is_public(it)));
    }

    #[test]
    fn reads_endpoints_but_never_names() {
        for (value, expected) in [
            ("10.0.2.2", Some("10.0.2.2:0")),
            ("10.0.2.2:19132", Some("10.0.2.2:19132")),
            ("[2606::1]:19133", Some("[2606::1]:19133")),
            ("[2606::1]", Some("[2606::1]:0")),
            ("2606::1", Some("[2606::1]:0")),
            ("::ffff:10.0.2.2", Some("10.0.2.2:0")),
            ("play.example.com", None),
            ("play.example.com:19132", None),
            ("10.0.2.2:0", None),
            ("10.0.2.2:65536", None),
            ("10.0.2.2:+5", None),
            ("10.0.2.2:", None),
            ("[2606::1]x", None),
            ("", None),
        ] {
            assert_eq!(parse_endpoint(value), expected.map(|e| e.parse().unwrap()), "{value}");
        }
    }

    #[tokio::test]
    async fn refuses_advertised_addresses_no_player_can_reach() {
        let resolve = |values: &[&str]| {
            let values: Vec<String> = values.iter().map(ToString::to_string).collect();
            async move { resolve_advertised(&values).await }
        };
        assert_eq!(
            resolve(&["10.0.2.2", " 10.0.2.2 ", "", "93.184.216.34:19133"]).await.unwrap(),
            ["10.0.2.2:0".parse().unwrap(), "93.184.216.34:19133".parse().unwrap()]
        );
        for refused in ["203.0.113.1", "300.1.1.1", "[fe80::zz]", "user@host", "host:0", "host:1:2"] {
            assert!(resolve(&[refused]).await.is_err(), "{refused}");
        }
        let many: Vec<String> = (0..33).map(|i| format!("10.0.0.{i}")).collect();
        assert!(resolve_advertised(&many).await.is_err());
    }
}
