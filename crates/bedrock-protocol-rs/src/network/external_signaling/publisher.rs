//! Keeps the endpoints a provider hands out current.
//!
//! Ported from: org/cloudburstmc/netty/signaling/provider/connectivity/MaintainedCandidatePublisher.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/provider/connectivity/MaintainedCandidatePublisher.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/provider/connectivity/EndpointConnectivityController.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/provider/connectivity/EndpointConnectivityController.java

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, UdpSocket};

use tracing::info;

use super::connectivity::{ConnectivityCheck, Method, Outcome};
use super::endpoints::Selection;
use super::profile::{ordered, Candidate, CandidateKind, Family, MAX_CANDIDATES};
use crate::network::nethernet::{scope, Scope};

/// What players are offered, and where checks should try to reach the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Publication {
    pub candidates: Vec<Candidate>,
    pub probes: Vec<Candidate>,
}

/// Decides which endpoints players are offered. One that checks could not reach is held back, but
/// still checked, so it comes back once it works.
pub(super) struct Publisher {
    selection: Selection,
    port: u16,
    /// Whether players get help to connect, for which every public endpoint has a use.
    assisted: bool,
    /// The STUN server of each family that has no public address.
    pub servers: HashMap<Family, SocketAddr>,
    /// What the servers see this host as.
    mapped: HashMap<Family, SocketAddr>,
    /// How often that changed.
    pub mapping_changes: u64,
    /// The address players on this host's own network reach it at.
    lan: HashMap<Family, SocketAddr>,
    /// The latest result of each region for each endpoint.
    checks: HashMap<(String, Method, SocketAddr), ConnectivityCheck>,
}

impl Publisher {
    pub fn new(selection: Selection, port: u16, assisted: bool) -> Self {
        Self {
            selection,
            port,
            assisted,
            servers: HashMap::new(),
            mapped: HashMap::new(),
            mapping_changes: 0,
            lan: HashMap::new(),
            checks: HashMap::new(),
        }
    }

    /// Whether this host needs help to find its public address.
    fn needs_server(&self, family: Family) -> bool {
        !self.selection.configured
            && self.selection.families.contains(&family)
            && self.selection.public(family).next().is_none()
    }

    pub fn needs_servers(&self) -> bool {
        Family::ALL.into_iter().any(|family| self.needs_server(family))
    }

    /// Sets the STUN servers to use. True when they are others than before.
    pub fn use_servers(
        &mut self,
        servers: &HashMap<Family, SocketAddr>,
        route_source: impl Fn(SocketAddr) -> Option<IpAddr>,
    ) -> bool {
        let mut changed = false;
        for (&family, &server) in servers {
            if !self.needs_server(family) || self.servers.insert(family, server) == Some(server) {
                continue;
            }
            changed = true;
            let lan = route_source(server).map(|address| SocketAddr::new(address, self.port));
            let lan = lan.filter(|lan| self.selection.private(family).any(|own| own == *lan));
            if let Some(lan) = lan.filter(|lan| self.lan.get(&family) != Some(lan)) {
                info!("Offering {lan} to players on this host's network as well");
            }
            match lan {
                Some(lan) => self.lan.insert(family, lan),
                None => self.lan.remove(&family),
            };
        }
        changed
    }

    /// The families players can get help with connecting for.
    pub fn assistable(&self) -> Vec<Family> {
        let assistable = |family: &Family| {
            if self.selection.configured {
                self.selection.public(*family).next().is_some()
            } else {
                self.selection.families.contains(family)
            }
        };
        Family::ALL.into_iter().filter(assistable).collect()
    }

    /// What to publish now, given the current mappings, each family's own one before its others.
    pub fn refresh(&mut self, mappings: &[SocketAddr]) -> Publication {
        let mut candidates = Vec::new();
        let mut probes = Vec::new();
        let mut local = Vec::new();
        for family in Family::ALL {
            let mapping = mappings.iter().copied().find(|mapping| Family::of(mapping.ip()) == family);
            let mapping = mapping.filter(|_| self.needs_server(family));
            let before = match mapping {
                Some(mapping) => self.mapped.insert(family, mapping),
                None => self.mapped.remove(&family),
            };
            if before != mapping {
                self.mapping_changes += 1;
                self.checks.retain(|(_, method, _), check| check.family != family || *method != Method::WarmStun);
            }

            // The ICE port too, for a router that moved the port on the way out. Checks take it back
            // where nothing forwards it.
            let twin = mapping.and_then(|mapping| self.twin(mapping));
            let reflexive = [mapping, twin].into_iter().flatten();
            let reflexive = reflexive.map(|endpoint| Candidate { endpoint, kind: CandidateKind::Reflexive });
            let direct: Vec<SocketAddr> = if self.selection.configured {
                self.selection.of_family(family).collect()
            } else {
                self.selection.public(family).collect()
            };
            let none = direct.is_empty() && mapping.is_none();
            let of_family: Vec<Candidate> = reflexive.chain(direct.into_iter().map(Candidate::host)).collect();

            // A twin that fails says nothing about the family
            let failed = |candidate: &Candidate| self.failed(candidate.endpoint);
            let fails = of_family.iter().any(|candidate| Some(candidate.endpoint) != twin && failed(candidate));
            if !self.selection.configured && (none || fails) {
                local.extend(self.selection.private(family).map(Candidate::host));
            } else if let Some(lan) = self.lan.get(&family) {
                // Players on this network reach it without looping through the router
                local.push(Candidate::host(*lan));
            }
            candidates.extend(of_family.iter().filter(|candidate| self.assisted || !failed(candidate)));
            probes.extend(of_family);
        }
        self.checks.retain(|(_, _, target), _| probes.iter().any(|probe| probe.endpoint == *target));
        candidates.extend(local);
        candidates.truncate(MAX_CANDIDATES);
        probes.truncate(MAX_CANDIDATES);
        Publication { candidates: ordered(candidates), probes: ordered(probes) }
    }

    /// Takes in what checks found. Only results for current public endpoints count, and an assisted
    /// join says nothing about them.
    pub fn report(&mut self, checks: Vec<ConnectivityCheck>, now: u64) {
        for check in checks {
            let conclusive = matches!(check.outcome, Outcome::Established | Outcome::NotEstablished);
            let Some(target) = check.target.filter(|target| scope(target.ip()) == Scope::Public) else {
                continue;
            };
            let tested = match check.method {
                Method::PerJoin => false,
                Method::WarmStun => self
                    .mapped
                    .get(&check.family)
                    .is_some_and(|mapping| *mapping == target || self.twin(*mapping) == Some(target)),
                Method::Defined | Method::Discovered => self.selection.public(check.family).any(|own| own == target),
            };
            if !conclusive || !tested || !check.holds_at(now) {
                continue;
            }
            let key = (check.region.clone(), check.method, target);
            let newer = self.checks.get(&key).is_none_or(|previous| {
                check.checked_at > previous.checked_at
                    || check.checked_at == previous.checked_at && check.outcome == Outcome::NotEstablished
            });
            if newer {
                self.checks.insert(key, check);
            }
        }
    }

    /// Whether a region failed to reach an endpoint and none got through. A result stays until there
    /// is another one, even when it is too old to be reported again.
    fn failed(&self, endpoint: SocketAddr) -> bool {
        let mut outcomes =
            self.checks.iter().filter(|((_, _, target), _)| *target == endpoint).map(|(_, check)| check.outcome);
        let mut failed = false;
        outcomes.all(|outcome| {
            failed |= outcome == Outcome::NotEstablished;
            outcome != Outcome::Established
        }) && failed
    }

    /// The address of a mapping on the ICE port, unless that is the mapping.
    fn twin(&self, mapping: SocketAddr) -> Option<SocketAddr> {
        (mapping.port() != self.port).then(|| SocketAddr::new(mapping.ip(), self.port))
    }
}

/// The address the system sends from to reach another one. Nothing is sent to find that out.
pub(super) fn route_source(target: SocketAddr) -> Option<IpAddr> {
    let any: IpAddr = if target.is_ipv4() { [0; 4].into() } else { [0u16; 8].into() };
    let socket = UdpSocket::bind((any, 0)).ok()?;
    socket.connect(target).ok()?;
    let source = socket.local_addr().ok()?.ip();
    (!source.is_unspecified()).then_some(source)
}

/// Ported from: org/cloudburstmc/netty/signaling/provider/connectivity/MaintainedCandidatePublisherTest.java
#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_789_400_000_000;
    const PORT: u16 = 19132;

    fn all(endpoints: &[&str]) -> Vec<SocketAddr> {
        endpoints.iter().map(|endpoint| endpoint.parse().unwrap()).collect()
    }

    fn publisher(own: &[&str], source: Option<&str>) -> Publisher {
        let selection = Selection::new(&[], all(own), Family::ALL.to_vec()).unwrap();
        let mut publisher = Publisher::new(selection, PORT, false);
        publisher.use_servers(&servers(), |server| source.filter(|_| server.is_ipv4()).map(|ip| ip.parse().unwrap()));
        publisher
    }

    fn servers() -> HashMap<Family, SocketAddr> {
        let servers = all(&["1.1.1.1:3478", "[2606:4700:4700::1111]:3478"]);
        servers.into_iter().map(|server| (Family::of(server.ip()), server)).collect()
    }

    fn mapped() -> Vec<SocketAddr> {
        all(&["8.8.8.8:43000", "[2606:4700:4700::1001]:43001"])
    }

    fn offered(publication: &Publication) -> Vec<SocketAddr> {
        publication.candidates.iter().map(|candidate| candidate.endpoint).collect()
    }

    fn check(method: Method, target: &str, outcome: Outcome) -> ConnectivityCheck {
        let target: SocketAddr = target.parse().unwrap();
        ConnectivityCheck {
            region: "unspecified".to_owned(),
            family: Family::of(target.ip()),
            method,
            target: Some(target),
            outcome,
            checked_at: NOW,
            expires_at: NOW + 60_000,
        }
    }

    #[test]
    fn a_failed_mapping_is_held_back_until_it_works_again() {
        let mut publisher = publisher(&["10.0.0.8:19132", "[fd00::8]:19132"], None);
        assert_eq!(offered(&publisher.refresh(&[])), all(&["10.0.0.8:19132", "[fd00::8]:19132"]));

        // Each mapping comes with its address on the ICE port
        let both = ["8.8.8.8:19132", "8.8.8.8:43000", "[2606:4700:4700::1001]:19132", "[2606:4700:4700::1001]:43001"];
        assert_eq!(offered(&publisher.refresh(&mapped())), all(&both));

        publisher.report(vec![check(Method::WarmStun, "8.8.8.8:43000", Outcome::NotEstablished)], NOW);
        let publication = publisher.refresh(&mapped());
        assert_eq!(offered(&publication), all(&["10.0.0.8:19132", "8.8.8.8:19132", both[2], both[3]]));
        assert_eq!(publication.probes.len(), 4, "it is still checked");

        let works = check(Method::WarmStun, "8.8.8.8:43000", Outcome::Established);
        publisher.report(vec![ConnectivityCheck { checked_at: NOW + 1000, ..works }], NOW + 1000);
        assert_eq!(offered(&publisher.refresh(&mapped())), all(&both));
    }

    #[test]
    fn a_failed_twin_is_held_back_alone() {
        let mut publisher = publisher(&["10.0.0.8:19132"], None);
        publisher.refresh(&mapped());
        publisher.report(vec![check(Method::WarmStun, "8.8.8.8:19132", Outcome::NotEstablished)], NOW);
        let publication = publisher.refresh(&mapped());
        let working = ["8.8.8.8:43000", "[2606:4700:4700::1001]:19132", "[2606:4700:4700::1001]:43001"];
        assert_eq!(offered(&publication), all(&working), "no private address while the mapping works");
        assert_eq!(publication.probes.len(), 4);
    }

    #[test]
    fn players_on_the_same_network_get_the_address_there() {
        let lan: SocketAddr = "10.0.0.8:19132".parse().unwrap();
        let mut on_lan = publisher(&["10.0.0.8:19132", "10.0.0.9:19132"], Some("10.0.0.8"));
        let offers = offered(&on_lan.refresh(&mapped()));
        assert_eq!(offers.len(), 5);
        assert!(offers.contains(&lan));

        on_lan.report(vec![check(Method::WarmStun, "8.8.8.8:43000", Outcome::NotEstablished)], NOW);
        let offers = offered(&on_lan.refresh(&mapped()));
        assert_eq!(offers.iter().filter(|endpoint| **endpoint == lan).count(), 1);
        assert!(offers.contains(&"10.0.0.9:19132".parse().unwrap()));

        let mut elsewhere = publisher(&["10.0.0.8:19132"], Some("10.0.0.7"));
        assert_eq!(offered(&elsewhere.refresh(&mapped())).len(), 4, "the port is not at that address");
        assert_eq!(route_source("127.0.0.1:9".parse().unwrap()), Some([127, 0, 0, 1].into()));
    }

    #[test]
    fn results_about_something_else_change_nothing() {
        let mut publisher = publisher(&["10.0.0.8:19132"], None);
        let before = publisher.refresh(&mapped());
        let failed = |method, target| check(method, target, Outcome::NotEstablished);
        let old = ConnectivityCheck {
            checked_at: NOW - 2000,
            expires_at: NOW - 1,
            ..failed(Method::WarmStun, "8.8.8.8:43000")
        };
        let unrelated = vec![
            failed(Method::PerJoin, "8.8.8.8:43000"),
            failed(Method::Defined, "8.8.8.8:43000"),
            failed(Method::WarmStun, "8.8.8.8:43001"),
            check(Method::WarmStun, "8.8.8.8:43000", Outcome::Unknown),
            old,
        ];
        publisher.report(unrelated, NOW);
        assert_eq!(publisher.refresh(&mapped()), before);
        assert_eq!(publisher.mapping_changes, 2, "one per family");
    }

    #[test]
    fn a_new_mapping_starts_over() {
        let mut publisher = publisher(&["10.0.0.8:19132"], None);
        publisher.refresh(&mapped());
        publisher.report(vec![check(Method::WarmStun, "8.8.8.8:43000", Outcome::NotEstablished)], NOW);
        assert!(offered(&publisher.refresh(&mapped())).contains(&"10.0.0.8:19132".parse().unwrap()));

        let remapped = all(&["8.8.4.4:43002", "[2606:4700:4700::1001]:43001"]);
        let offers = offered(&publisher.refresh(&remapped));
        assert_eq!(offers.len(), 4);
        assert!(offers.contains(&remapped[0]) && !offers.contains(&"10.0.0.8:19132".parse().unwrap()));
        assert_eq!(publisher.mapping_changes, 3);

        assert_eq!(offered(&publisher.refresh(&[])), all(&["10.0.0.8:19132"]), "the mapping is gone");
        assert_eq!(offered(&publisher.refresh(&mapped())).len(), 4);
    }

    #[test]
    fn a_family_with_a_public_address_needs_no_server() {
        let mut publisher = publisher(&["8.8.8.8:19132", "10.0.0.8:19132"], None);
        assert_eq!(publisher.servers.keys().collect::<Vec<_>>(), [&Family::V6]);
        assert_eq!(offered(&publisher.refresh(&[])), all(&["8.8.8.8:19132"]));
        publisher.report(vec![check(Method::Discovered, "8.8.8.8:19132", Outcome::NotEstablished)], NOW);
        assert_eq!(offered(&publisher.refresh(&[])), all(&["10.0.0.8:19132"]));
        assert_eq!(publisher.assistable(), Family::ALL);
    }

    #[test]
    fn configured_endpoints_are_offered_as_they_are() {
        let private = all(&["10.0.0.8:29132"]);
        let selection = Selection::new(&private, all(&["8.8.8.8:19132"]), Family::ALL.to_vec()).unwrap();
        let mut publisher = Publisher::new(selection, PORT, false);
        assert!(!publisher.needs_servers());
        assert!(!publisher.use_servers(&servers(), |_| None));
        assert_eq!(offered(&publisher.refresh(&mapped())), private);
        assert!(publisher.assistable().is_empty());

        // Each is held back on its own, and not only as long as the result is reported
        let public = all(&["8.8.4.4:29132", "8.8.8.8:29132"]);
        let selection = Selection::new(&public, Vec::new(), Family::ALL.to_vec()).unwrap();
        let mut publisher = Publisher::new(selection, PORT, false);
        publisher.report(vec![check(Method::Defined, "8.8.8.8:29132", Outcome::NotEstablished)], NOW);
        for _ in 0..2 {
            let publication = publisher.refresh(&[]);
            assert_eq!(offered(&publication), public[..1]);
            assert_eq!(publication.probes.len(), 2);
            publisher.report(Vec::new(), NOW + 60_001);
        }
        let works = ConnectivityCheck {
            checked_at: NOW + 60_002,
            expires_at: NOW + 120_000,
            ..check(Method::Defined, "8.8.8.8:29132", Outcome::Established)
        };
        publisher.report(vec![works], NOW + 60_002);
        assert_eq!(offered(&publisher.refresh(&[])), public);
    }

    #[test]
    fn assisted_joins_have_a_use_for_failed_endpoints() {
        let selection =
            Selection::new(&[], all(&["8.8.8.8:19132", "10.0.0.8:19132"]), Family::ALL.to_vec()).unwrap();
        let mut publisher = Publisher::new(selection, PORT, true);
        assert!(publisher.use_servers(&servers(), |_| None));
        assert!(!publisher.use_servers(&servers(), |_| None), "nothing new");
        publisher.report(vec![check(Method::Discovered, "8.8.8.8:19132", Outcome::NotEstablished)], NOW);
        assert_eq!(offered(&publisher.refresh(&[])), all(&["10.0.0.8:19132", "8.8.8.8:19132"]));
        assert_eq!(publisher.assistable(), Family::ALL);
    }

    #[test]
    fn one_region_that_gets_through_is_enough() {
        let mut publisher = publisher(&["8.8.8.8:19132", "8.8.4.4:19132"], None);
        let from = |region: &str, target, outcome| ConnectivityCheck {
            region: region.to_owned(),
            ..check(Method::Discovered, target, outcome)
        };
        let checks = vec![
            from("lim1", "8.8.8.8:19132", Outcome::Established),
            from("vin1", "8.8.8.8:19132", Outcome::NotEstablished),
            from("lim1", "8.8.4.4:19132", Outcome::NotEstablished),
        ];
        publisher.report(checks, NOW);
        assert_eq!(offered(&publisher.refresh(&[])), all(&["8.8.8.8:19132"]));
        publisher.report(vec![from("lim1", "8.8.8.8:19132", Outcome::NotEstablished)], NOW);
        let publication = publisher.refresh(&[]);
        assert!(publication.candidates.is_empty());
        assert_eq!(publication.probes.len(), 2);
    }
}
