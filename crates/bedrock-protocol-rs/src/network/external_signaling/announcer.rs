//! What this host currently tells its provider about itself.
//!
//! Ported from: org/cloudburstmc/netty/signaling/admission/NativeProviderTransport.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/admission/NativeProviderTransport.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/provider/NativeProviderHostFactory.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/provider/NativeProviderHostFactory.java

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::task::JoinSet;
use tracing::debug;

use super::connectivity::ConnectivityCheck;
use super::endpoints::{announced, relays, warnings, Selection};
use super::host::Host;
use super::profile::{
    current, ordered, Candidate, CandidateKind, Family, HostProfile, HostProfileSnapshot, SharedVersions, Versions,
};
use super::publisher::{route_source, Publication, Publisher};
use super::unix_millis;
use crate::network::nethernet::{discover, scope, Discovered, HostPort, Scope};

const LOOK_UP_TIMEOUT: Duration = Duration::from_secs(5);

/// How a host finds out where players reach it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Finding {
    /// Ask the provider's STUN servers for the public address.
    pub stun: bool,
    /// Let the provider help players to connect.
    pub assisted: bool,
    /// The provider runs on this machine, so loopback addresses are fine.
    pub local_provider: bool,
}

enum Source {
    /// The configured endpoints and what this host holds at the time.
    Listed { configured: Vec<SocketAddr>, local_provider: bool, known: Vec<Candidate> },
    /// Endpoints that are watched.
    Maintained(Box<Maintained>),
}

struct Maintained {
    publisher: Publisher,
    published: Publication,
    mapping_changes: u64,
    /// Whether to ask STUN servers all the time, instead of once per join.
    warming: bool,
    discovered: Discovered,
    /// Asks them until this is dropped.
    discovery: JoinSet<()>,
}

pub(super) struct Announcer {
    host: Arc<Host>,
    source: Mutex<Source>,
    versions: SharedVersions,
}

impl Announcer {
    /// Also returns what to tell the operator about the endpoints.
    pub fn new(
        host: Arc<Host>,
        configured: Vec<SocketAddr>,
        finding: Finding,
    ) -> Result<(Self, Vec<&'static str>), String> {
        let mux = &host.mux;
        let mut to_tell = Vec::new();
        let source = if finding.stun || finding.assisted {
            let selection = Selection::of(mux, &configured)?;
            let warming = !selection.configured && !finding.assisted;
            let mut publisher = Publisher::new(selection, mux.port(), finding.assisted);
            Source::Maintained(Box::new(Maintained {
                published: publisher.refresh(&[]),
                mapping_changes: publisher.mapping_changes,
                publisher,
                warming,
                discovered: Discovered::default(),
                discovery: JoinSet::new(),
            }))
        } else {
            let endpoints = listed(&host, &configured, finding.local_provider)?;
            to_tell = warnings(&endpoints);
            let known = endpoints.into_iter().map(Candidate::host).collect();
            Source::Listed { configured, local_provider: finding.local_provider, known }
        };
        let versions = Versions { candidates: 1, publication: 1, open: true };
        Ok((Self { host, source: Mutex::new(source), versions: Arc::new(Mutex::new(versions)) }, to_tell))
    }

    fn source(&self) -> MutexGuard<'_, Source> {
        self.source.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, update: impl FnOnce(&mut Versions)) {
        update(&mut self.versions.lock().unwrap_or_else(PoisonError::into_inner));
    }

    /// As if this host got other addresses.
    #[cfg(test)]
    pub fn move_away(&self) {
        self.update(|versions| {
            versions.candidates += 1;
            versions.publication += 1;
        });
    }

    /// Goes up whenever players should be offered something else.
    pub fn version(&self) -> u64 {
        current(&self.versions).publication
    }

    /// Keeps the endpoints and keys current. To be called about every second.
    pub fn tick(&self) {
        self.host.keys.retire(unix_millis());
        if let Source::Maintained(maintained) = &mut *self.source() {
            self.refresh(maintained);
        }
    }

    fn refresh(&self, maintained: &mut Maintained) {
        let next = maintained.publisher.refresh(&maintained.discovered.endpoints());
        let mapping_changes = maintained.publisher.mapping_changes;
        let moved = next.probes != maintained.published.probes || mapping_changes != maintained.mapping_changes;
        if moved || next.candidates != maintained.published.candidates {
            self.update(|versions| {
                versions.candidates += u64::from(moved);
                versions.publication += 1;
            });
        }
        maintained.published = next;
        maintained.mapping_changes = mapping_changes;
    }

    /// Everything the provider has to know, as of now.
    pub fn snapshot(&self) -> Result<HostProfileSnapshot, String> {
        let newest = self.host.keys.newest(unix_millis());
        let admission_key_id = newest.ok_or("No active background admission key")?;
        let mut source = self.source();
        let (candidates, probe_candidates, assistable) = match &mut *source {
            Source::Listed { configured, local_provider, known } => {
                let endpoints = listed(&self.host, configured, *local_provider)?;
                let endpoints: Vec<Candidate> = endpoints.into_iter().map(Candidate::host).collect();
                if ordered(endpoints.clone()) != ordered(known.clone()) {
                    self.update(|versions| versions.candidates += 1);
                }
                known.clone_from(&endpoints);
                let assistable = |family: &Family| public(&endpoints, *family).next().is_some();
                (endpoints.clone(), endpoints.clone(), Family::ALL.into_iter().filter(assistable).collect())
            }
            Source::Maintained(maintained) => {
                let Publication { candidates, probes } = maintained.published.clone();
                (candidates, probes, maintained.publisher.assistable())
            }
        };
        Ok(HostProfileSnapshot {
            profile: HostProfile {
                candidates,
                incarnation: self.host.incarnation.clone(),
                assisted_families: None,
                admission_key_id,
                dtls_fingerprint: self.host.identity.fingerprint.clone(),
            },
            probe_candidates,
            assistable,
            taken: current(&self.versions),
            versions: self.versions.clone(),
        })
    }

    /// Uses the provider's STUN servers, if this host has a use for any.
    pub async fn use_stun_servers(&self, servers: &[HostPort]) {
        let needed = matches!(&*self.source(), Source::Maintained(maintained) if maintained.publisher.needs_servers());
        if !needed {
            return;
        }
        let mut found = HashMap::new();
        for server in servers {
            let addresses = match tokio::time::timeout(LOOK_UP_TIMEOUT, server.look_up()).await {
                Ok(Ok(addresses)) => addresses,
                // Nothing says that this host cannot be reached
                Ok(Err(error)) => {
                    debug!("Could not look the provider's STUN server {server} up: {error}");
                    continue;
                }
                Err(_) => {
                    debug!("Looking the provider's STUN server {server} up takes too long");
                    continue;
                }
            };
            let usable = addresses.into_iter().filter(|address| {
                !address.ip().is_unspecified() && !address.ip().is_multicast()
            });
            for address in usable {
                found.entry(Family::of(address.ip())).or_insert(address);
            }
        }
        let mut source = self.source();
        let Source::Maintained(maintained) = &mut *source else {
            return;
        };
        if !current(&self.versions).open {
            return;
        }
        if maintained.publisher.use_servers(&found, route_source) && maintained.warming {
            let servers = maintained.publisher.servers.values().map(|server| HostPort::from(*server)).collect();
            maintained.discovered = Discovered::default();
            maintained.discovery = JoinSet::new();
            maintained.discovery.spawn(discover(self.host.mux.clone(), servers, maintained.discovered.clone()));
        }
        self.refresh(maintained);
    }

    /// Takes in what the provider's checks found out about these endpoints.
    pub fn report_checks(&self, candidate_version: u64, checks: Vec<ConnectivityCheck>) {
        let mut source = self.source();
        let Source::Maintained(maintained) = &mut *source else {
            return;
        };
        let now = current(&self.versions);
        if now.open && now.candidates == candidate_version {
            maintained.publisher.report(checks, unix_millis());
            self.refresh(maintained);
        }
    }

    /// Where a player who gets help can reach this host: its public address in each family, or else
    /// the STUN server to ask for one.
    pub fn assistance(&self) -> Assistance {
        let source = self.source();
        let (probes, servers) = match &*source {
            Source::Listed { known, .. } => (known, HashMap::new()),
            Source::Maintained(maintained) => (&maintained.published.probes, maintained.publisher.servers.clone()),
        };
        let own = |family: Family| Some((family, public(probes, family).next()?));
        Assistance { public: Family::ALL.into_iter().filter_map(own).collect(), servers }
    }

    /// Lets nobody in from now on, and has nothing to announce anymore.
    pub fn drain(&self) {
        self.host.drain();
        self.update(|versions| versions.open = false);
        if let Source::Maintained(maintained) = &mut *self.source() {
            maintained.discovery = JoinSet::new();
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Assistance {
    pub public: HashMap<Family, SocketAddr>,
    pub servers: HashMap<Family, SocketAddr>,
}

fn public(candidates: &[Candidate], family: Family) -> impl Iterator<Item = SocketAddr> + '_ {
    candidates
        .iter()
        .filter(move |candidate| candidate.kind == CandidateKind::Host && candidate.family() == family)
        .map(|candidate| candidate.endpoint)
        .filter(|endpoint| scope(endpoint.ip()) == Scope::Public)
}

fn listed(host: &Host, configured: &[SocketAddr], local_provider: bool) -> Result<Vec<SocketAddr>, String> {
    let mux = &host.mux;
    if mux.is_relayed() {
        relays(configured, |endpoint| mux.is_at(endpoint), local_provider)
    } else {
        announced(configured, mux.hosts(), local_provider)
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/admission/NativeMaintainedCandidateTest.java
#[cfg(test)]
mod tests {
    use super::super::connectivity::{Method, Outcome};
    use super::super::profile::Stale;
    use super::super::issuing::TestKey;
    use super::super::testing::Arrivals;
    use super::*;
    use crate::network::nethernet::tests::{eventually, stun_server};

    const LOCAL: Finding = Finding { stun: false, assisted: false, local_provider: true };
    const PUBLIC: &str = "93.184.216.34:19132";

    fn announcer(arrivals: &Arrivals, configured: &[&str], finding: Finding) -> Announcer {
        let configured = configured.iter().map(|endpoint| endpoint.parse().unwrap()).collect();
        Announcer::new(arrivals.host.clone(), configured, finding).unwrap().0
    }

    fn endpoints(candidates: &[Candidate]) -> Vec<String> {
        candidates.iter().map(|candidate| candidate.endpoint.to_string()).collect()
    }

    #[tokio::test]
    async fn listed_endpoints_are_announced_the_most_promising_first() {
        let arrivals = Arrivals::open("127.0.0.1:0").await;
        let own = arrivals.host.mux.hosts()[0].to_string();
        let (announcer, told) = Announcer::new(arrivals.host.clone(), Vec::new(), LOCAL).unwrap();
        assert!(told[0].starts_with("Only private/shared or local addresses are advertised."), "{told:?}");
        assert_eq!(announcer.snapshot().err().unwrap(), "No active background admission key");
        drop(announcer);

        TestKey::installed(&arrivals.host);
        let announcer = self::announcer(&arrivals, &["10.0.0.8:19132", PUBLIC], LOCAL);
        let snapshot = announcer.snapshot().unwrap();
        assert_eq!(endpoints(&snapshot.profile.candidates), [PUBLIC, "10.0.0.8:19132", &own]);
        assert_eq!(snapshot.probe_candidates, snapshot.profile.candidates);
        assert_eq!(snapshot.assistable, [Family::V4]);
        assert_eq!(snapshot.profile.admission_key_id, "K001");
        assert_eq!(announcer.assistance().public[&Family::V4].to_string(), PUBLIC);
        announcer.tick();
        assert_eq!(snapshot.require_current(), Ok(()));
        announcer.drain();
        assert_eq!(snapshot.require_current(), Err(Stale::Closed));
        assert!(!arrivals.host.is_serving());

        // Loopback is only for a provider on this machine
        let elsewhere = Finding { local_provider: false, ..LOCAL };
        assert!(Announcer::new(arrivals.host.clone(), Vec::new(), elsewhere).is_err());
    }

    #[tokio::test]
    async fn a_public_address_that_was_found_is_announced_until_checks_fail() {
        let arrivals = Arrivals::open("127.0.0.1:0").await;
        TestKey::installed(&arrivals.host);
        let announcer = announcer(&arrivals, &[], Finding { stun: true, ..Finding::default() });
        let before = announcer.snapshot().unwrap();
        assert_eq!(before.profile.candidates, []);

        let mapped: SocketAddr = "93.184.216.34:40404".parse().unwrap();
        let server = stun_server(mapped).await;
        announcer.use_stun_servers(&[server.into()]).await;
        eventually("the mapping", || {
            announcer.tick();
            announcer.version() > before.taken.publication
        })
        .await;
        assert_eq!(before.require_current(), Err(Stale::Changed));
        let found = announcer.snapshot().unwrap();
        let twin = SocketAddr::new(mapped.ip(), arrivals.host.mux.port());
        assert_eq!(found.taken.candidates, before.taken.candidates + 1);
        let mut expected = [mapped.to_string(), twin.to_string()];
        expected.sort_by_key(|endpoint| endpoint.parse::<SocketAddr>().unwrap().port());
        assert_eq!(endpoints(&found.profile.candidates), expected);

        // Asking the same server again changes nothing
        announcer.use_stun_servers(&[server.into()]).await;
        announcer.tick();
        assert_eq!(found.require_current(), Ok(()));

        let now = unix_millis();
        let failed = ConnectivityCheck {
            region: "eu".to_owned(),
            family: Family::V4,
            method: Method::WarmStun,
            target: Some(twin),
            outcome: Outcome::NotEstablished,
            checked_at: now,
            expires_at: now + 60_000,
        };
        announcer.report_checks(before.taken.candidates, vec![failed.clone()]);
        assert_eq!(found.require_current(), Ok(()), "that was about other endpoints");
        announcer.report_checks(found.taken.candidates, vec![failed]);
        let held_back = announcer.snapshot().unwrap();
        assert_eq!(endpoints(&held_back.profile.candidates), [mapped.to_string()]);
        assert_eq!(held_back.probe_candidates, found.probe_candidates, "it is still checked");
        assert_eq!(held_back.taken.candidates, found.taken.candidates);
        assert_eq!(held_back.taken.publication, found.taken.publication + 1);
    }

    #[tokio::test]
    async fn hosts_that_help_players_ask_when_they_join() {
        let arrivals = Arrivals::open("127.0.0.1:0").await;
        TestKey::installed(&arrivals.host);
        let announcer = announcer(&arrivals, &[], Finding { assisted: true, ..Finding::default() });
        let server = stun_server("93.184.216.34:40404".parse().unwrap()).await;
        announcer.use_stun_servers(&[server.into()]).await;
        let help = announcer.assistance();
        assert_eq!((help.public.len(), help.servers[&Family::V4]), (0, server));
        assert_eq!(announcer.snapshot().unwrap().assistable, [Family::V4]);
        tokio::time::sleep(Duration::from_millis(100)).await;
        announcer.tick();
        assert_eq!(announcer.snapshot().unwrap().profile.candidates, [], "it does not ask all the time");
    }
}
