//! Which endpoints a provider is told, before anything is known about whether they work.
//!
//! Ported from: org/cloudburstmc/netty/signaling/provider/ProviderEndpoint.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/provider/ProviderEndpoint.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/provider/connectivity/EndpointSelection.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/provider/connectivity/EndpointSelection.java

use std::net::{IpAddr, SocketAddr};

use super::profile::{Family, MAX_CANDIDATES};
use crate::network::nethernet::{expanded, scope, Scope, UdpMux};

fn is_public(endpoint: &SocketAddr) -> bool {
    scope(endpoint.ip()) == Scope::Public
}

/// Whether to tell a provider about an address. Only one on this machine has a use for loopback.
fn is_announceable(address: IpAddr, local_provider: bool) -> bool {
    match scope(address) {
        Scope::Public | Scope::Private => true,
        Scope::Loopback => local_provider,
        Scope::Unusable => false,
    }
}

/// What players of a host get that neither looks for its public address nor assists joins: the
/// configured endpoints and the host's own, the most promising ones first.
pub(super) fn announced(
    configured: &[SocketAddr],
    own: Vec<SocketAddr>,
    local_provider: bool,
) -> Result<Vec<SocketAddr>, String> {
    let mut endpoints = checked(configured, local_provider)?;
    endpoints.extend(own.into_iter().filter(|endpoint| is_announceable(endpoint.ip(), local_provider)));
    if endpoints.is_empty() {
        return Err("No usable UDP endpoints; configure nxs.advertise-addresses for external forwarding".to_owned());
    }
    ranked(endpoints)
}

/// The same for a host players only reach through PROXY protocol relays, which the configured
/// endpoints name.
pub(super) fn relays(
    configured: &[SocketAddr],
    is_own: impl Fn(SocketAddr) -> bool,
    local_provider: bool,
) -> Result<Vec<SocketAddr>, String> {
    let endpoints = checked(configured, local_provider)?;
    if endpoints.is_empty() {
        return Err("No UDP endpoints; configure nxs.advertise-addresses naming the PROXY protocol relays".to_owned());
    }
    if let Some(own) = endpoints.iter().find(|endpoint| is_own(**endpoint)) {
        return Err(format!(
            "{own} is this host's own gameplay endpoint, which players only reach through the PROXY protocol relays"
        ));
    }
    ranked(endpoints)
}

fn checked(configured: &[SocketAddr], local_provider: bool) -> Result<Vec<SocketAddr>, String> {
    if configured.iter().any(|endpoint| endpoint.port() == 0 || !is_announceable(endpoint.ip(), local_provider)) {
        return Err("Advertised endpoint must be a usable numeric unicast IP and UDP port".to_owned());
    }
    Ok(configured.to_vec())
}

fn ranked(mut endpoints: Vec<SocketAddr>) -> Result<Vec<SocketAddr>, String> {
    endpoints.sort_by_cached_key(|endpoint| {
        (!is_public(endpoint), endpoint.is_ipv4(), expanded(endpoint.ip()), endpoint.port())
    });
    endpoints.dedup();
    if endpoints.len() > MAX_CANDIDATES {
        return Err(
            "More than 32 UDP endpoints; bind to a specific address to limit interface discovery".to_owned()
        );
    }
    Ok(endpoints)
}

/// What to tell the operator about endpoints not every player can reach.
pub(super) fn warnings(announced: &[SocketAddr]) -> Vec<&'static str> {
    let mut warnings = Vec::new();
    if !announced.iter().any(is_public) {
        warnings.push(
            "Only private/shared or local addresses are advertised. Clients need LAN, VPN or routed connectivity to \
             these endpoints. External signaling providers may advertise them; Warden does not relay game traffic.",
        );
    }
    if announced.iter().all(SocketAddr::is_ipv6) {
        warnings.push(
            "Only IPv6 endpoints are advertised. Clients without working IPv6 connectivity to this host cannot join. \
             Configure a reachable IPv4 endpoint for IPv4 clients.",
        );
    }
    warnings
}

/// Where players could reach a host that keeps track of its public address.
#[derive(Debug, Clone)]
pub(super) struct Selection {
    /// Whether the operator listed the endpoints. Then nothing else is ever offered.
    pub configured: bool,
    endpoints: Vec<SocketAddr>,
    /// What the UDP port takes.
    pub families: Vec<Family>,
}

impl Selection {
    pub fn of(mux: &UdpMux, configured: &[SocketAddr]) -> Result<Self, String> {
        let families = Family::ALL.into_iter().filter(|family| mux.takes(*family == Family::V6)).collect();
        Self::new(configured, mux.hosts(), families)
    }

    pub fn new(configured: &[SocketAddr], own: Vec<SocketAddr>, families: Vec<Family>) -> Result<Self, String> {
        let endpoints = if configured.is_empty() {
            own.into_iter().filter(|endpoint| is_announceable(endpoint.ip(), false)).collect()
        } else {
            checked(configured, false)?
        };
        Ok(Self { configured: !configured.is_empty(), endpoints: ranked(endpoints)?, families })
    }

    pub fn of_family(&self, family: Family) -> impl Iterator<Item = SocketAddr> + '_ {
        self.endpoints.iter().copied().filter(move |endpoint| Family::of(endpoint.ip()) == family)
    }

    pub fn public(&self, family: Family) -> impl Iterator<Item = SocketAddr> + '_ {
        self.of_family(family).filter(is_public)
    }

    pub fn private(&self, family: Family) -> impl Iterator<Item = SocketAddr> + '_ {
        self.of_family(family).filter(|endpoint| scope(endpoint.ip()) == Scope::Private)
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/provider/ProviderEndpointTest.java
/// Ported from: org/cloudburstmc/netty/signaling/provider/connectivity/EndpointSelectionTest.java
#[cfg(test)]
mod tests {
    use super::*;

    fn all(endpoints: &[&str]) -> Vec<SocketAddr> {
        endpoints.iter().map(|endpoint| endpoint.parse().unwrap()).collect()
    }

    #[test]
    fn announces_configured_and_own_endpoints_the_public_ones_first() {
        let own = all(&[
            "169.254.1.1:19133",
            "192.168.1.5:19133",
            "100.64.0.6:19133",
            "8.8.8.8:19133",
            "8.8.8.8:19133",
            "[fd00::1]:19133",
            "[2606:4700:4700::1111]:19133",
        ]);
        let announced = announced(&all(&["8.8.8.8:29133"]), own, false).unwrap();
        let expected = [
            "[2606:4700:4700::1111]:19133",
            "8.8.8.8:19133",
            "8.8.8.8:29133",
            "[fd00::1]:19133",
            "100.64.0.6:19133",
            "192.168.1.5:19133",
        ];
        assert_eq!(announced, all(&expected));
        assert!(warnings(&announced).is_empty(), "public forwarding makes up for private addresses");
    }

    #[test]
    fn warns_about_endpoints_few_players_reach() {
        let [private, only_v6] = warnings(&all(&["[fd00::1]:19133"]))[..] else {
            panic!("both apply");
        };
        assert!(private.contains("does not relay"));
        assert!(only_v6.contains("IPv6"));
        assert_eq!(warnings(&all(&["10.0.0.1:19133"])), [private]);
        assert_eq!(warnings(&all(&["[2606:4700:4700::1111]:19133"])), [only_v6]);
    }

    #[test]
    fn useless_endpoints_are_never_announced() {
        for useless in ["0.0.0.0", "[::]", "169.254.1.1", "[fe80::1]", "127.0.0.1", "224.0.0.1", "203.0.113.1"] {
            let endpoint = all(&[&format!("{useless}:19133")]);
            assert!(announced(&endpoint, all(&["8.8.8.8:1"]), false).is_err(), "{useless}");
            assert!(announced(&[], endpoint.clone(), false).is_err(), "{useless}");
            assert!(Selection::new(&endpoint, all(&["8.8.8.8:1"]), Family::ALL.to_vec()).is_err(), "{useless}");
        }
        assert!(announced(&all(&["8.8.8.8:0"]), Vec::new(), false).is_err());
        assert!(announced(&[], Vec::new(), false).is_err());
        let loopback = all(&["127.0.0.1:19133"]);
        assert_eq!(announced(&[], loopback.clone(), true), Ok(loopback), "a provider on this machine takes it");
        let many: Vec<SocketAddr> = (1..=33).map(|port| ([8, 8, 8, 8], port).into()).collect();
        assert!(announced(&many, Vec::new(), false).unwrap_err().contains("More than 32"));
    }

    #[test]
    fn relays_stand_in_for_the_host() {
        let is_own = |endpoint: SocketAddr| endpoint == "192.168.1.5:19133".parse().unwrap();
        assert!(relays(&all(&["192.168.1.5:19133"]), is_own, false).unwrap_err().contains("own gameplay endpoint"));
        assert!(relays(&[], is_own, false).unwrap_err().contains("PROXY protocol relays"));
        let same_host = all(&["192.168.1.5:19165"]);
        assert_eq!(relays(&same_host, is_own, false), Ok(same_host));
    }

    #[test]
    fn configured_endpoints_exclude_everything_found() {
        let own = all(&["1.1.1.1:19133", "[2606:4700:4700::1111]:19133", "10.0.0.1:19133", "127.0.0.1:19133"]);
        let configured = all(&["8.8.8.8:29133"]);
        let selection = Selection::new(&configured, own.clone(), Family::ALL.to_vec()).unwrap();
        assert!(selection.configured);
        assert_eq!(selection.of_family(Family::V4).collect::<Vec<_>>(), configured);
        assert_eq!(selection.of_family(Family::V6).count(), 0);

        let found = Selection::new(&[], own, Family::ALL.to_vec()).unwrap();
        assert!(!found.configured);
        assert_eq!(found.public(Family::V4).collect::<Vec<_>>(), all(&["1.1.1.1:19133"]));
        assert_eq!(found.private(Family::V4).collect::<Vec<_>>(), all(&["10.0.0.1:19133"]));
        assert_eq!(found.of_family(Family::V6).count(), 1);
    }
}
