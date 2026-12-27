//! What a provider found out about reaching this host, and what an operator reads about it.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ConnectivityLog.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ConnectivityLog.java

use std::collections::HashMap;
use std::net::SocketAddr;

use serde_json::Value;
use tracing::Level;

use super::contract::{text, whole};
use super::log::LogSink;
use super::profile::{endpoint_of, Candidate, Family, HostProfileSnapshot};
use super::unix_millis;

/// The most results one answer carries: three regions, two families and three methods.
const MAX_CHECKS: usize = 18;
const MAX_CHECK_LIFETIME: u64 = 300_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Established,
    NotEstablished,
    Unknown,
    Unavailable,
}

/// How a check found the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Method {
    /// At a configured endpoint.
    Defined,
    /// At an address the host holds.
    Discovered,
    /// At what a STUN server sees the host as.
    WarmStun,
    /// Through an assisted join.
    PerJoin,
}

/// One attempt to reach this host from somewhere.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ConnectivityCheck {
    pub region: String,
    pub family: Family,
    pub method: Method,
    pub target: Option<SocketAddr>,
    pub outcome: Outcome,
    pub checked_at: u64,
    pub expires_at: u64,
}

impl ConnectivityCheck {
    fn parse(value: &Value) -> Result<Self, String> {
        let region = text(value, "region")?;
        let named = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
        if !(1..=32).contains(&region.len()) || !region.bytes().all(named) {
            return Err("Invalid connectivity region".to_owned());
        }
        let family = Family::from_number(whole(value, "family")?).ok_or("Invalid connectivity check")?;
        let method = match value.get("method").map(|_| text(value, "method")).transpose()? {
            None | Some("defined") => Method::Defined,
            Some("discovered") => Method::Discovered,
            Some("warm_stun") => Method::WarmStun,
            Some("per_join") => Method::PerJoin,
            Some(_) => return Err("Invalid connectivity method/target".to_owned()),
        };
        let target = value.get("target").map(endpoint_of).transpose()?;
        if target.is_some_and(|target| Family::of(target.ip()) != family) {
            return Err("Invalid connectivity method/target".to_owned());
        }
        let outcome = match text(value, "outcome")? {
            "established" => Outcome::Established,
            "not-established" => Outcome::NotEstablished,
            "unknown" => Outcome::Unknown,
            "unavailable" => Outcome::Unavailable,
            _ => return Err("Unknown connectivity outcome".to_owned()),
        };
        let (checked_at, expires_at) = (whole(value, "checkedAt")?, whole(value, "expiresAt")?);
        if expires_at <= checked_at || expires_at - checked_at > MAX_CHECK_LIFETIME {
            return Err("Invalid connectivity check".to_owned());
        }
        Ok(Self { region: region.to_owned(), family, method, target, outcome, checked_at, expires_at })
    }

    pub fn holds_at(&self, now: u64) -> bool {
        self.checked_at <= now && now < self.expires_at
    }
}

/// The results in the connectivity extension of a heartbeat's response that hold now, or `None`
/// when it has none for these endpoints.
pub(super) fn parse_checks(data: &Value, candidate_revision: u64) -> Result<Option<Vec<ConnectivityCheck>>, String> {
    if data.get("checks").is_none() || whole(data, "candidateRevision")? != candidate_revision {
        return Ok(None);
    }
    let checks = data["checks"].as_array().ok_or("Invalid provider field: checks")?;
    if checks.len() > MAX_CHECKS {
        return Err("Connectivity feedback bound".to_owned());
    }
    let mut checks = checks.iter().map(ConnectivityCheck::parse).collect::<Result<Vec<_>, _>>()?;
    let now = unix_millis();
    checks.retain(|check| check.holds_at(now));
    Ok(Some(checks))
}

/// Says which families players can reach and how checks went, once per change.
pub(super) struct ConnectivityLog {
    sink: LogSink,
    /// Whether assisted joins are configured.
    assisted: bool,
    /// Whether connection checks are.
    checks: bool,
    announced: bool,
    revision: u64,
    reported: HashMap<(String, Family, Method), (u64, ConnectivityCheck)>,
    publications: HashMap<Family, String>,
    available: HashMap<Family, bool>,
}

impl ConnectivityLog {
    pub fn new(sink: LogSink, assisted: bool, checks: bool) -> Self {
        Self {
            sink,
            assisted,
            checks,
            announced: false,
            revision: 0,
            reported: HashMap::new(),
            publications: HashMap::new(),
            available: HashMap::new(),
        }
    }

    fn assists(&self, snapshot: &HostProfileSnapshot, family: Family) -> bool {
        self.assisted && snapshot.assistable.contains(&family)
    }

    /// Says which families players can reach, when that changes.
    pub fn published(&mut self, snapshot: &HostProfileSnapshot) {
        if !self.announced {
            self.announced = true;
            let state = |on: bool| if on { "on" } else { "off" };
            self.log(
                Level::DEBUG,
                format!("Assisted joins {}, connection checks {}.", state(self.assisted), state(self.checks)),
            );
            if !self.checks {
                let message = "Connection checks are turned off, so server reachability cannot be checked.";
                self.log(Level::WARN, message.to_owned());
            }
        }
        for family in Family::ALL {
            let number = family.number();
            let offered = endpoints(&snapshot.profile.candidates, family);
            let probes = endpoints(&snapshot.probe_candidates, family);
            let assisted = self.assists(snapshot, family);
            let decision = format!("offered={offered:?}, test targets={probes:?}, assisted={assisted}");
            if self.publications.get(&family) == Some(&decision) {
                continue;
            }
            let usable = !offered.is_empty() || assisted;
            let before = self.available.insert(family, usable);
            if usable && before != Some(true) {
                self.log(Level::INFO, format!("IPv{number} is available for player connections."));
            } else if !usable && (before == Some(true) || before.is_none() && !probes.is_empty()) {
                let more = if self.checks { " Connection checks will continue." } else { "" };
                self.log(Level::WARN, format!("IPv{number} has no available player address.{more}"));
            }
            self.log(Level::DEBUG, format!("IPv{number} addresses: {decision}."));
            self.publications.insert(family, decision);
        }
    }

    /// Says what checks found out. A result that did not change only repeats at debug.
    pub fn checked(&mut self, snapshot: &HostProfileSnapshot, mut checks: Vec<ConnectivityCheck>) {
        let revision = snapshot.taken.candidates;
        if revision < self.revision {
            return;
        }
        self.revision = revision;
        self.published(snapshot);
        let candidates = &snapshot.profile.candidates;
        let now = unix_millis();
        checks.retain(|check| check.holds_at(now));
        checks.sort_by_key(|check| check.checked_at);
        for check in checks {
            let key = (check.region.clone(), check.family, check.method);
            let previous = self.reported.insert(key.clone(), (revision, check.clone()));
            if let Some((at, previous)) = &previous {
                if *at == revision && previous.checked_at >= check.checked_at {
                    self.reported.insert(key, (*at, previous.clone())); // The provider repeats what it knows
                    continue;
                }
            }
            let method = match check.method {
                Method::PerJoin => "assisted",
                Method::WarmStun => "automatically discovered",
                Method::Defined | Method::Discovered => "direct",
            };
            let result = match check.outcome {
                Outcome::Established => "passed",
                Outcome::NotEstablished => "failed",
                Outcome::Unknown => "was inconclusive",
                Outcome::Unavailable => "could not run",
            };
            let number = check.family.number();
            let message = format!("IPv{number} {method} connection check from {} {result}.", check.region);
            // An assisted check reaches a different temporary endpoint each time
            let unchanged = previous.is_some_and(|(_, previous)| {
                previous.outcome == check.outcome
                    && (check.method == Method::PerJoin || previous.target == check.target)
            });
            if unchanged {
                self.log(Level::DEBUG, message);
            } else if check.outcome == Outcome::Established {
                self.log(Level::INFO, message);
            } else if check.outcome == Outcome::NotEstablished {
                let offered = |target: &SocketAddr| candidates.iter().any(|candidate| candidate.endpoint == *target);
                let impact = if self.assists(snapshot, check.family) {
                    "Some players may still be able to connect."
                } else {
                    match &check.target {
                        None => "Player addresses are unchanged.",
                        Some(target) if offered(target) => "Other regions can still reach this address.",
                        Some(_) => "This address is temporarily unavailable to players.",
                    }
                };
                let target = check.target.or(candidates.first().map(|candidate| candidate.endpoint));
                let port =
                    target.map_or("the server's UDP port".to_owned(), |target| format!("UDP port {}", target.port()));
                self.log(Level::WARN, format!("{message} {impact} Check {port} in your firewall."));
            } else {
                let more = "Player addresses are unchanged. Checks will retry automatically.";
                self.log(Level::WARN, format!("{message} {more}"));
            }
            self.log(Level::DEBUG, format!("Check details: {check:?}"));
        }
    }

    fn log(&self, level: Level, message: String) {
        (self.sink)(level, message);
    }
}

fn endpoints(candidates: &[Candidate], family: Family) -> Vec<SocketAddr> {
    let of_family = candidates.iter().filter(|candidate| candidate.family() == family);
    of_family.map(|candidate| candidate.endpoint).collect()
}

/// Ported from: org/cloudburstmc/netty/signaling/ConnectivityLogTest.java
#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use super::super::profile::{HostProfile, Versions};
    use super::super::testing::Logged;
    use super::Outcome::*;
    use super::*;

    const TARGET: &[&str] = &["203.0.113.10:19133"];

    fn log(assisted: bool, checks: bool) -> (Logged, ConnectivityLog) {
        let logged = Logged::default();
        let log = ConnectivityLog::new(logged.sink(), assisted, checks);
        (logged, log)
    }

    fn snapshot(revision: u64, offered: &[&str], probes: &[&str], assisted: bool) -> HostProfileSnapshot {
        let candidates = |endpoints: &[&str]| -> Vec<Candidate> {
            endpoints.iter().map(|endpoint| Candidate::host(endpoint.parse().unwrap())).collect()
        };
        let taken = Versions { candidates: revision, publication: revision, open: true };
        HostProfileSnapshot {
            profile: HostProfile {
                candidates: candidates(offered),
                incarnation: String::new(),
                assisted_families: None,
                admission_key_id: String::new(),
                dtls_fingerprint: String::new(),
            },
            probe_candidates: candidates(probes),
            assistable: if assisted { Family::ALL.to_vec() } else { Vec::new() },
            taken,
            versions: Arc::new(Mutex::new(taken)),
        }
    }

    fn check(region: &str, method: Method, target: &str, outcome: Outcome, checked_at: u64) -> ConnectivityCheck {
        let target: SocketAddr = target.parse().unwrap();
        ConnectivityCheck {
            region: region.to_owned(),
            family: Family::of(target.ip()),
            method,
            target: Some(target),
            outcome,
            checked_at,
            expires_at: checked_at + 60_000,
        }
    }

    #[test]
    fn only_a_changed_result_is_worth_a_line() {
        let (logged, mut log) = log(true, true);
        let snapshot = snapshot(1, &[], &[], true);
        log.published(&snapshot);
        logged.take();
        let now = unix_millis() - 5000;
        for (target, outcome, at) in [
            ("203.0.113.10:1", NotEstablished, now),
            ("203.0.113.10:1", NotEstablished, now), // Repeated by the next heartbeat
            ("203.0.113.11:1", NotEstablished, now + 1),
            ("203.0.113.12:1", Established, now + 2),
            ("203.0.113.13:1", Established, now + 3),
            ("203.0.113.14:1", NotEstablished, now + 4),
        ] {
            log.checked(&snapshot, vec![check("lim1", Method::PerJoin, target, outcome, at)]);
        }
        let results: Vec<(Level, bool)> = logged
            .take()
            .iter()
            .filter(|(_, message)| !message.starts_with("Check details"))
            .map(|(level, message)| (*level, message.starts_with("IPv4 assisted connection check from lim1 passed.")))
            .collect();
        assert_eq!(
            results,
            [
                (Level::WARN, false),
                (Level::DEBUG, false),
                (Level::INFO, true),
                (Level::DEBUG, true),
                (Level::WARN, false)
            ]
        );
    }

    #[test]
    fn regions_families_and_methods_count_on_their_own() {
        let (logged, mut log) = log(true, true);
        let now = unix_millis() - 100;
        let checks = vec![
            check("lim1", Method::PerJoin, "203.0.113.10:19133", NotEstablished, now),
            check("vin1", Method::PerJoin, "203.0.113.10:19133", Established, now),
            check("lim1", Method::PerJoin, "[2001:db8::1]:19133", Established, now),
            check("lim1", Method::Defined, "203.0.113.10:19133", Established, now),
        ];
        log.checked(&snapshot(1, TARGET, TARGET, true), checks);
        for (level, message) in [
            (
                Level::WARN,
                "IPv4 assisted connection check from lim1 failed. Some players may still be able to connect.",
            ),
            (Level::INFO, "IPv4 assisted connection check from vin1 passed."),
            (Level::INFO, "IPv6 assisted connection check from lim1 passed."),
            (Level::INFO, "IPv4 direct connection check from lim1 passed."),
        ] {
            assert_eq!(logged.at(level, message).len(), 1, "{message}");
        }
    }

    #[test]
    fn new_endpoints_do_not_repeat_the_same_failure() {
        let (logged, mut log) = log(false, true);
        let now = unix_millis() - 100;
        let first = check("lim1", Method::Defined, TARGET[0], NotEstablished, now);
        log.checked(&snapshot(1, TARGET, TARGET, false), vec![first.clone()]);
        log.checked(&snapshot(2, TARGET, TARGET, false), vec![first]);
        let late = check("lim1", Method::Defined, TARGET[0], Established, now + 10);
        log.checked(&snapshot(1, TARGET, TARGET, false), vec![late]);
        assert_eq!(logged.at(Level::WARN, "check from lim1 failed.").len(), 1);
        assert_eq!(logged.at(Level::DEBUG, "check from lim1 failed.").len(), 1);
        assert!(logged.at(Level::INFO, "passed").is_empty(), "it was about endpoints that are gone");

        let moved = check("lim1", Method::Defined, "203.0.113.11:19133", NotEstablished, now + 1);
        log.checked(&snapshot(2, TARGET, TARGET, false), vec![moved]);
        assert_eq!(logged.at(Level::WARN, "check from lim1 failed.").len(), 2);
    }

    #[test]
    fn says_what_a_failure_means_for_players() {
        let (logged, mut log) = log(false, true);
        let now = unix_millis() - 100;
        let failed = check("lim1", Method::WarmStun, TARGET[0], NotEstablished, now);
        log.checked(&snapshot(1, &[], TARGET, false), vec![failed]);
        assert_eq!(logged.at(Level::WARN, "IPv4 has no available player address. Connection checks will").len(), 1);
        let withdrawn = "This address is temporarily unavailable to players. Check UDP port 19133 in your firewall.";
        assert_eq!(logged.at(Level::WARN, withdrawn).len(), 1);

        let passed = check("lim1", Method::WarmStun, TARGET[0], Established, now + 1);
        log.checked(&snapshot(1, TARGET, TARGET, false), vec![passed]);
        assert_eq!(logged.at(Level::INFO, "IPv4 is available for player connections.").len(), 1);
        assert_eq!(logged.at(Level::INFO, "automatically discovered connection check from lim1 passed.").len(), 1);

        let regional = check("vin1", Method::Defined, TARGET[0], NotEstablished, now);
        log.checked(&snapshot(1, TARGET, TARGET, false), vec![regional]);
        assert_eq!(logged.at(Level::WARN, "Other regions can still reach this address.").len(), 1);
    }

    #[test]
    fn unclear_results_warn_once_and_outdated_ones_never() {
        let (logged, mut log) = log(false, true);
        let snapshot = snapshot(1, TARGET, TARGET, false);
        let now = unix_millis() - 1000;
        let direct = |region, outcome, at| check(region, Method::Defined, TARGET[0], outcome, at);
        log.checked(
            &snapshot,
            vec![
                direct("lim1", Unknown, now),
                direct("vin1", Unavailable, now),
                direct("old", NotEstablished, now - 60_001),
                direct("future", NotEstablished, now + 10_000),
            ],
        );
        log.checked(&snapshot, vec![direct("lim1", Unknown, now + 1), direct("vin1", Unavailable, now + 1)]);
        assert_eq!(logged.at(Level::WARN, "Player addresses are unchanged.").len(), 2);
        assert_eq!(logged.at(Level::DEBUG, "was inconclusive.").len(), 1);
        assert_eq!(logged.at(Level::DEBUG, "could not run.").len(), 1);
        assert!(logged.at(Level::WARN, "failed.").is_empty());
    }

    #[test]
    fn checks_that_are_off_are_announced_once() {
        let (logged, mut log) = log(false, false);
        log.published(&snapshot(1, TARGET, TARGET, false));
        log.published(&snapshot(1, TARGET, TARGET, false));
        assert_eq!(logged.at(Level::WARN, "Connection checks are turned off").len(), 1);
    }

    #[test]
    fn reads_only_results_for_the_current_endpoints() {
        let now = unix_millis();
        let check = |region: &str, checked_at: u64, more: Value| {
            let mut check = json!({"region": region, "family": 4, "outcome": "not-established",
                "checkedAt": checked_at, "expiresAt": checked_at + 60_000});
            check.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            check
        };
        let target = json!({"target": {"address": "203.0.113.10", "port": 19133}, "method": "warm_stun"});
        let data = |checks: Value| json!({"candidateRevision": 7, "checks": checks});
        let read = |checks: Value| parse_checks(&data(checks), 7);

        let current = json!([check("lim1", now - 1, target), check("vin1", now - 60_001, json!({}))]);
        let checks = read(current.clone()).unwrap().unwrap();
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0].target, Some(TARGET[0].parse().unwrap()));
        assert_eq!((checks[0].method, checks[0].outcome), (Method::WarmStun, NotEstablished));
        assert_eq!(parse_checks(&data(current), 8), Ok(None));
        assert_eq!(parse_checks(&json!({"diagnostics": true}), 7), Ok(None));

        for wrong in [
            json!({"region": "a b"}),
            json!({"family": 5}),
            json!({"family": 6, "target": {"address": "203.0.113.10", "port": 1}}),
            json!({"method": "guess"}),
            json!({"outcome": "maybe"}),
            json!({"expiresAt": now + 300_000}),
        ] {
            assert!(read(json!([check("lim1", now - 1, wrong.clone())])).is_err(), "{wrong}");
        }
        let many: Vec<Value> = (0..19).map(|i| check(&format!("r{i}"), now - 1, json!({}))).collect();
        assert!(read(json!(many)).is_err());
    }
}
