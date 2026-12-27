//! What a host tells a provider about how players reach it.
//!
//! Ported from: org/cloudburstmc/netty/signaling/ProviderTransport.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/ProviderTransport.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/admission/NativeCandidateSnapshot.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/admission/NativeCandidateSnapshot.java

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{json, Value};

use super::contract::{text, whole};
use crate::network::nethernet::{expanded, parse_ip, MAX_ADVERTISED_MESSAGE_SIZE};

/// The most endpoints a host publishes.
pub(super) const MAX_CANDIDATES: usize = 32;
const SCTP_PORT: u16 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Family {
    V4,
    V6,
}

impl Family {
    pub const ALL: [Self; 2] = [Self::V4, Self::V6];

    pub fn of(address: IpAddr) -> Self {
        if address.is_ipv4() {
            Self::V4
        } else {
            Self::V6
        }
    }

    pub fn number(self) -> u8 {
        match self {
            Self::V4 => 4,
            Self::V6 => 6,
        }
    }

    pub(super) fn from_number(number: u64) -> Option<Self> {
        Self::ALL.into_iter().find(|family| u64::from(family.number()) == number)
    }
}

/// How an endpoint was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum CandidateKind {
    /// Configured, or an address this host holds.
    Host,
    /// What a STUN server sees this host as.
    Reflexive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Candidate {
    pub endpoint: SocketAddr,
    pub kind: CandidateKind,
}

impl Candidate {
    pub fn host(endpoint: SocketAddr) -> Self {
        Self { endpoint, kind: CandidateKind::Host }
    }

    pub fn family(&self) -> Family {
        Family::of(self.endpoint.ip())
    }
}

/// Each candidate once, always in the same order.
pub(super) fn ordered(mut candidates: Vec<Candidate>) -> Vec<Candidate> {
    candidates.sort_by_cached_key(|candidate| {
        let endpoint = candidate.endpoint;
        (candidate.family(), expanded(endpoint.ip()), endpoint.port(), candidate.kind)
    });
    candidates.dedup();
    candidates
}

pub(super) fn candidates_json(candidates: &[Candidate]) -> Value {
    candidates
        .iter()
        .enumerate()
        .map(|(index, candidate)| {
            json!({
                "address": expanded(candidate.endpoint.ip()),
                "port": candidate.endpoint.port(),
                "foundation": (index + 1).to_string(),
                "priority": 2_130_706_431 - index * 256,
                "type": match candidate.kind {
                    CandidateKind::Host => "host",
                    CandidateKind::Reflexive => "srflx",
                }
            })
        })
        .collect()
}

/// Reads an endpoint with a numeric address.
pub(super) fn endpoint_of(value: &Value) -> Result<SocketAddr, String> {
    let address = parse_ip(text(value, "address")?).ok_or("Invalid provider field: address")?;
    let port = u16::try_from(whole(value, "port")?).ok().filter(|port| *port != 0);
    Ok(SocketAddr::new(address, port.ok_or("Invalid provider field: port")?))
}

/// What a provider needs to send players here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HostProfile {
    pub candidates: Vec<Candidate>,
    /// Names this run of the host. Tokens are only good for one.
    pub incarnation: String,
    /// The families the host lets players find it through a STUN server for, once they join. Only
    /// while it can be told about each of them.
    pub assisted_families: Option<Vec<Family>>,
    /// The key the provider seals tokens with.
    pub admission_key_id: String,
    pub dtls_fingerprint: String,
}

impl HostProfile {
    pub fn to_json(&self) -> Value {
        let mut admission = json!({
            "capability": "nethernet.stateless-admission.v1",
            "incarnation": self.incarnation
        });
        if let Some(families) = &self.assisted_families {
            admission["assistedFamilies"] = families.iter().map(|family| family.number()).collect();
        }
        json!({
            "candidates": candidates_json(&self.candidates),
            "statelessAdmission": admission,
            "admissionKeyId": self.admission_key_id,
            "dtlsFingerprint": self.dtls_fingerprint,
            "maxMessageSize": MAX_ADVERTISED_MESSAGE_SIZE,
            "sctpPort": SCTP_PORT
        })
    }
}

/// Why a snapshot no longer holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stale {
    /// The endpoints changed. A new snapshot has the current ones.
    Changed,
    /// The host stopped taking players.
    Closed,
}

/// Counts the changes of the endpoints a host has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Versions {
    /// Goes up with every other set of endpoints to check.
    pub candidates: u64,
    /// Goes up with every other set of endpoints to offer as well.
    pub publication: u64,
    pub open: bool,
}

pub(super) type SharedVersions = Arc<Mutex<Versions>>;

pub(super) fn current(versions: &SharedVersions) -> Versions {
    *versions.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A profile together with what tells whether it still holds.
#[derive(Clone)]
pub(super) struct HostProfileSnapshot {
    pub profile: HostProfile,
    /// Where checks should try to reach this host, which outlasts a failed check.
    pub probe_candidates: Vec<Candidate>,
    /// The families this host could assist joins for.
    pub assistable: Vec<Family>,
    pub taken: Versions,
    pub versions: SharedVersions,
}

impl HostProfileSnapshot {
    pub fn require_current(&self) -> Result<(), Stale> {
        match current(&self.versions) {
            Versions { open: false, .. } => Err(Stale::Closed),
            now if now == self.taken => Ok(()),
            _ => Err(Stale::Changed),
        }
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/admission/NativeCandidateSnapshotTest.java
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidates_are_ordered_and_named_once() {
        let host = |endpoint: &str| Candidate::host(endpoint.parse().unwrap());
        let reflexive = Candidate { kind: CandidateKind::Reflexive, ..host("203.0.113.1:19132") };
        let sorted = ordered(vec![
            host("[2001:db8::1]:19132"),
            reflexive,
            host("203.0.113.1:19133"),
            host("203.0.113.1:19132"),
            host("[2001:db8::1]:19132"),
        ]);
        assert_eq!(
            sorted,
            [host("203.0.113.1:19132"), reflexive, host("203.0.113.1:19133"), host("[2001:db8::1]:19132")]
        );
        let json = candidates_json(&sorted[1..]);
        assert_eq!(
            json,
            json!([
                {"address": "203.0.113.1", "port": 19132, "foundation": "1", "priority": 2130706431, "type": "srflx"},
                {"address": "203.0.113.1", "port": 19133, "foundation": "2", "priority": 2130706175, "type": "host"},
                {"address": "2001:db8:0:0:0:0:0:1", "port": 19132, "foundation": "3", "priority": 2130705919,
                    "type": "host"}
            ])
        );
        assert_eq!(endpoint_of(&json[2]), Ok("[2001:db8::1]:19132".parse().unwrap()));
        assert!(endpoint_of(&json!({"address": "example.com", "port": 1})).is_err());
        assert!(endpoint_of(&json!({"address": "203.0.113.1", "port": 0})).is_err());
    }
}
