//! Checks of the provider whether players could reach this host.
//!
//! A check connects the way a player does, with a token that names no player. It gets one message
//! echoed and never becomes a player's connection.
//!
//! Ported from: org/cloudburstmc/netty/signaling/diagnostic/NativeDiagnosticHostGate.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/diagnostic/NativeDiagnosticHostGate.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/diagnostic/DiagnosticHostPolicy.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/diagnostic/DiagnosticHostPolicy.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/diagnostic/DiagnosticAdmissionCodec.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/diagnostic/DiagnosticAdmissionCodec.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/diagnostic/DiagnosticExchange.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/diagnostic/DiagnosticExchange.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/diagnostic/DiagnosticChannels.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/diagnostic/DiagnosticChannels.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/diagnostic/DiagnosticSdp.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/diagnostic/DiagnosticSdp.java

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use str0m::channel::{ChannelConfig, ChannelId, Reliability};
use str0m::config::Fingerprint;
use str0m::{Event, IceConnectionState, IceCreds, Input, Output};
use tracing::debug;

use super::admission::{hex, Admission, Claims};
use super::announcer::Assistance;
use super::assisted::{connecting, own_candidate, IsCurrent};
use super::control::{is_data_channel_section, is_fingerprint, is_number, only, AssistedJoin};
use super::host::Host;
use super::profile::{current, Family, SharedVersions};
use super::unix_millis;
use crate::network::nethernet::{
    answer_from, answering, scope, Datagram, Link, Parties, Scope, Wire, MAX_ADVERTISED_MESSAGE_SIZE,
    RELIABLE_CHANNEL_LABEL, UNRELIABLE_CHANNEL_LABEL,
};

pub(super) const MAX_OFFER_BYTES: usize = 16_384;
/// The longest a check may take, which is more than any player gets.
pub(super) const MAX_ATTEMPT: Duration = Duration::from_secs(60);
const MAX_HANDSHAKE: Duration = Duration::from_secs(15);
/// The provider leaves once it has its echo. This is for one that does not.
const LINGER: Duration = Duration::from_secs(1);
/// How often a check is asked whether it is still wanted.
const REVIEW: Duration = Duration::from_millis(100);
const MAX_ACTIVE: usize = 4;
/// Checks remembered so that none runs twice.
const MAX_USED: usize = 16;

const FRAME: usize = 56;
const FRAME_START: [u8; 6] = [0, b'N', b'X', b'D', b'P', 1];
const PING: u8 = 2;
const PONG: u8 = 3;

/// What a check may try to reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Target {
    /// An endpoint this host announced.
    Endpoint(SocketAddr),
    /// This host through an assisted join.
    Assisted(Family),
}

/// Which checks this host answers.
pub(super) struct Policy {
    /// The registration the provider checks.
    pub instance_id: String,
    pub generation: u64,
    pub targets: HashSet<Target>,
    /// The set of endpoints the targets are from. Another set ends every check of this one.
    pub candidates: u64,
    pub versions: SharedVersions,
    /// In milliseconds since 1970. Checks that began before then may finish.
    pub expires_at: u64,
}

impl Policy {
    fn allows(&self, target: Target, candidates: u64) -> bool {
        let now = current(&self.versions);
        now.open && now.candidates == candidates && self.candidates == candidates && self.targets.contains(&target)
    }
}

/// What a check's token carries on top of a player's.
struct Purpose {
    offer_digest: [u8; 32],
    candidates: u64,
    target: Target,
    family: Family,
}

impl Purpose {
    fn read(claims: &Claims) -> Option<Self> {
        let extra: &[u8; 59] = claims.diagnostic.as_slice().try_into().ok()?;
        let family = if extra[40] & 0x80 == 0 { Family::V4 } else { Family::V6 };
        let address: [u8; 16] = extra[41..57].try_into().ok()?;
        let address = match family {
            Family::V4 if address[..12] == [0; 12] => {
                IpAddr::V4(Ipv4Addr::new(address[12], address[13], address[14], address[15]))
            }
            Family::V6 if Ipv6Addr::from(address).to_ipv4_mapped().is_none() => IpAddr::V6(address.into()),
            _ => return None,
        };
        let port = u16::from_be_bytes([extra[57], extra[58]]);
        let target = match extra[40] & 0x7f {
            1 if port != 0 => Target::Endpoint(SocketAddr::new(address, port)),
            2 if port == 0 && address.is_unspecified() => Target::Assisted(family),
            _ => return None,
        };
        let valid = claims.sctp_port == 5000
            && claims.max_message_size == MAX_ADVERTISED_MESSAGE_SIZE as u32
            && claims.ice_password.len() <= 30;
        valid.then(|| Self {
            offer_digest: extra[..32].try_into().expect("the length is right"),
            candidates: u64::from_be_bytes(extra[32..40].try_into().expect("the length is right")),
            target,
            family,
        })
    }
}

#[derive(Default)]
pub(super) struct Diagnostics(Mutex<State>);

#[derive(Default)]
struct State {
    policy: Option<Arc<Policy>>,
    /// The checks that began, with when their token is over.
    used: HashMap<[u8; 16], u64>,
    /// Where the checks of now come from.
    active: HashSet<SocketAddr>,
}

impl Diagnostics {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn allow(&self, policy: Policy) {
        self.state().policy = Some(Arc::new(policy));
    }

    /// Ends every check and takes none from now on.
    pub fn withdraw(&self) {
        self.state().policy = None;
    }

    #[cfg(test)]
    pub fn is_allowed(&self) -> bool {
        self.policy().is_ok()
    }

    fn policy(&self) -> Result<Arc<Policy>, String> {
        self.state().policy.clone().ok_or_else(|| "Diagnostic assistance unavailable".to_owned())
    }
}

impl Host {
    /// Takes a check whose first packet arrived.
    pub fn check(self: &Arc<Self>, admission: Admission, first: Datagram) -> Result<(), String> {
        let purpose = Purpose::read(&admission.claims).ok_or(REFUSED)?;
        let own_family = Family::of(first.source.ip()) == purpose.family;
        if !own_family || !matches!(purpose.target, Target::Endpoint(_)) {
            return Err(REFUSED.to_owned());
        }
        let place = self.begin(&admission, &purpose, first.source)?;
        let claims = &admission.claims;
        let parties = Parties {
            local: IceCreds { ufrag: admission.local_ufrag.clone(), pass: admission.local_password.clone() },
            certificate: Some(self.identity.certificate.clone()),
            remote: IceCreds { ufrag: admission.remote_ufrag.clone(), pass: claims.ice_password.clone() },
            fingerprint: Fingerprint { hash_func: "sha-256".to_owned(), bytes: claims.fingerprint.to_vec() },
            dtls_active: true,
        };
        let link = answering(&self.sides(), parties)?;
        let ufrag = admission.local_ufrag.clone();
        let source = first.source;
        self.run_check(link, admission, purpose, place, Arc::new(|| true), Arc::new(move |from| from == source));
        self.mux.deliver(&ufrag, first);
        Ok(())
    }

    /// Takes a check of the way players with help get in, and returns the answer to its offer.
    pub async fn assist_check(
        self: &Arc<Self>,
        join: &AssistedJoin,
        help: &Assistance,
        is_current: IsCurrent,
    ) -> Result<String, String> {
        let policy = self.diagnostics.policy()?;
        let (offer, _) = join.transport()?;
        let admission = self.keys.open(&join.local_ufrag, &offer.ice_ufrag, unix_millis()).ok_or(REFUSED)?;
        let purpose = Purpose::read(&admission.claims).filter(|_| admission.claims.is_diagnostic()).ok_or(REFUSED)?;
        let claimed = offered(&join.offer, purpose.family).ok_or(REFUSED)?;
        let genuine = is_current()
            && join.is_diagnostic()
            && join.host_fingerprint.eq_ignore_ascii_case(&self.identity.fingerprint)
            && (&join.instance_id, join.generation) == (&policy.instance_id, policy.generation)
            && matches!(purpose.target, Target::Assisted(_))
            && hex(&admission.claims.identity_binding) == join.id
            && admission.claims.expires_at == join.expires_at
            && admission.local_password == join.local_password
            && offer.ice_pwd == admission.claims.ice_password
            && offer.fingerprint.1 == admission.claims.fingerprint
            && purpose.offer_digest[..] == Sha256::digest(&join.offer)[..];
        // The provider does not know what a private address is outside, so its first packet says
        let hidden = claimed.host && purpose.family == Family::V4 && scope(claimed.endpoint.ip()) == Scope::Private;
        let loopback = self.mux.is_loopback();
        let allowed = move |from: SocketAddr| {
            let scope = scope(from.ip());
            scope == Scope::Public || loopback && scope == Scope::Loopback
        };
        if !genuine || !(hidden || allowed(claimed.endpoint)) {
            return Err(REFUSED.to_owned());
        }
        let place = self.begin(&admission, &purpose, claimed.endpoint)?;

        let expires = Instant::now() + Duration::from_millis(join.expires_at.saturating_sub(unix_millis()));
        let (own, kind) = own_candidate(self, &[claimed.endpoint], help, expires).await?;
        if !self.is_authorized(&admission, &purpose, &is_current) || self.mux.is_registered(&join.local_ufrag) {
            return Err(REFUSED.to_owned());
        }
        let candidates = if hidden { &[][..] } else { &offer.candidates[..] };
        let link = connecting(self, join, &offer, candidates)?;
        let local = IceCreds { ufrag: join.local_ufrag.clone(), pass: join.local_password.clone() };
        let answer = answer_from(&local, &self.identity.fingerprint, own, kind);
        let family = purpose.family;
        let from = move |from: SocketAddr| Family::of(from.ip()) == family && allowed(from);
        self.run_check(link, admission, purpose, place, is_current, Arc::new(from));
        Ok(answer)
    }

    /// Makes sure that a check runs once, and that there is room.
    fn begin(self: &Arc<Self>, admission: &Admission, purpose: &Purpose, source: SocketAddr) -> Result<Place, String> {
        let now = unix_millis();
        let claims = &admission.claims;
        let has_room = self.has_room();
        let mut state = self.diagnostics.state();
        let state = &mut *state;
        state.used.retain(|_, expires_at| *expires_at > now);
        let policy = state.policy.as_ref().filter(|policy| {
            now < policy.expires_at
                && claims.expires_at <= policy.expires_at
                && policy.allows(purpose.target, purpose.candidates)
        });
        let in_time = claims.expires_at > now
            && claims.expires_at - now <= MAX_ATTEMPT.as_millis() as u64
            && self.keys.holds(admission.key_id(), now, claims.expires_at);
        let new = !state.used.contains_key(&claims.identity_binding) && !state.active.contains(&source);
        let room = has_room && state.active.len() < MAX_ACTIVE && state.used.len() < MAX_USED;
        if policy.is_none() || !in_time || !new || !room || !self.is_serving() {
            return Err(REFUSED.to_owned());
        }
        state.used.insert(claims.identity_binding, claims.expires_at);
        state.active.insert(source);
        Ok(Place { host: self.clone(), source })
    }

    fn is_authorized(&self, admission: &Admission, purpose: &Purpose, is_current: &IsCurrent) -> bool {
        let policy = self.diagnostics.policy();
        let now = unix_millis();
        policy.is_ok_and(|policy| policy.allows(purpose.target, purpose.candidates))
            && now < admission.claims.expires_at
            && self.keys.uses(admission, now)
            && is_current()
    }

    fn run_check(
        self: &Arc<Self>,
        link: Link,
        admission: Admission,
        purpose: Purpose,
        place: Place,
        is_current: IsCurrent,
        is_expected: Arc<dyn Fn(SocketAddr) -> bool + Send + Sync>,
    ) {
        let (route, datagrams) = self.mux.register(&admission.local_ufrag);
        let check = Check {
            wire: Wire::new(link, route, datagrams, self.sides(), Arc::default()),
            attempt: admission.claims.identity_binding,
            is_expected,
            reliable: None,
            unreliable: None,
            ping: None,
            echoed: None,
        };
        let attempt = hex(&admission.claims.identity_binding);
        let remaining = Duration::from_millis(admission.claims.expires_at.saturating_sub(unix_millis()));
        let handshake_over = Instant::now() + remaining.min(MAX_HANDSHAKE);
        tokio::spawn(async move {
            let is_authorized = || place.host.is_authorized(&admission, &purpose, &is_current);
            #[expect(clippy::large_futures, reason = "nothing waits for it but the task, which is on the heap")]
            let result = check.run(handshake_over, is_authorized).await;
            debug!("A check of the external signaling provider ({attempt}) ended: {result}");
        });
    }
}

const REFUSED: &str = "Diagnostic value invalid or unauthorized";

/// One check's room, free again once this is dropped. Its token stays used.
struct Place {
    host: Arc<Host>,
    source: SocketAddr,
}

impl Drop for Place {
    fn drop(&mut self) {
        self.host.diagnostics.state().active.remove(&self.source);
    }
}

/// The connection of one check.
struct Check {
    wire: Wire,
    attempt: [u8; 16],
    /// Whether the provider sends from there.
    is_expected: Arc<dyn Fn(SocketAddr) -> bool + Send + Sync>,
    reliable: Option<ChannelId>,
    unreliable: Option<ChannelId>,
    /// What to echo once both channels are open.
    ping: Option<[u8; 32]>,
    echoed: Option<Instant>,
}

impl Check {
    /// Echoes one message, and returns how it went.
    async fn run(mut self, handshake_over: Instant, is_authorized: impl Fn() -> bool) -> &'static str {
        let result = loop {
            if !is_authorized() {
                break "expired_or_withdrawn";
            }
            let wake = match self.drain().await {
                Ok(wake) => wake,
                Err(failure) => break failure,
            };
            let now = Instant::now();
            match self.echoed {
                Some(echoed) if now >= echoed + LINGER => break "pong_sent",
                None if now >= handshake_over => break "handshake_timeout",
                _ => {}
            }
            let handled = tokio::select! {
                datagram = self.wire.next() => match datagram {
                    Some(datagram) if (self.is_expected)(datagram.source) => self.wire.receive(datagram),
                    Some(_) => Ok(()),
                    None => break "transport_failed",
                },
                () = tokio::time::sleep_until(wake.min(now + REVIEW).into()) => {
                    self.wire.rtc.handle_input(Input::Timeout(Instant::now()))
                }
            };
            if handled.is_err() {
                break self.gone();
            }
        };
        // Tells the provider, as far as that takes no answer
        if self.wire.rtc.close().is_ok() {
            while let Ok(Output::Transmit(datagram)) = self.wire.rtc.poll_output() {
                self.wire.transmit(&datagram).await;
            }
        }
        result
    }

    /// What it means that the other side is gone.
    fn gone(&self) -> &'static str {
        if self.echoed.is_some() {
            "pong_sent"
        } else {
            "transport_failed"
        }
    }

    async fn drain(&mut self) -> Result<Instant, &'static str> {
        loop {
            match self.wire.rtc.poll_output() {
                Ok(Output::Timeout(wake)) => return Ok(wake),
                Ok(Output::Transmit(datagram)) => self.wire.transmit(&datagram).await,
                Ok(Output::Event(event)) => {
                    self.on_event(event)?;
                    self.echo()?;
                }
                Err(_) => return Err(self.gone()),
            }
        }
    }

    fn on_event(&mut self, event: Event) -> Result<(), &'static str> {
        const BROKEN: &str = "invalid_diagnostic_protocol";
        match event {
            Event::ChannelOpen(id, label) => {
                let config = self.wire.rtc.channel(id).and_then(|channel| channel.config().cloned());
                let slot = match label.as_str() {
                    RELIABLE_CHANNEL_LABEL => &mut self.reliable,
                    UNRELIABLE_CHANNEL_LABEL => &mut self.unreliable,
                    _ => return Err(BROKEN),
                };
                if slot.is_some() || !config.is_some_and(|config| is_like_a_players(&config)) {
                    return Err(BROKEN);
                }
                *slot = Some(id);
            }
            Event::ChannelData(data) => {
                let first = self.ping.is_none() && self.echoed.is_none() && Some(data.id) == self.reliable;
                let ping = if first && data.binary { self.read(&data.data) } else { None };
                self.ping = Some(ping.ok_or(BROKEN)?);
            }
            Event::ChannelClose(_)
            | Event::Closed
            | Event::IceConnectionStateChange(IceConnectionState::Disconnected) => return Err(self.gone()),
            _ => {}
        }
        Ok(())
    }

    fn read(&self, frame: &[u8]) -> Option<[u8; 32]> {
        let valid = frame.len() == FRAME
            && frame[..6] == FRAME_START
            && frame[6..8] == [PING, 0]
            && frame[8..24] == self.attempt;
        frame.get(24..).filter(|_| valid)?.try_into().ok()
    }

    fn echo(&mut self) -> Result<(), &'static str> {
        let (Some(reliable), Some(_)) = (self.reliable, self.unreliable) else {
            return Ok(());
        };
        if self.echoed.is_some() {
            return Ok(());
        }
        let Some(value) = self.ping.take() else {
            return Ok(());
        };
        let pong = [&FRAME_START[..], &[PONG, 0], &self.attempt, &value].concat();
        let sent =
            self.wire.rtc.channel(reliable).is_some_and(|mut channel| matches!(channel.write(true, &pong), Ok(true)));
        if !sent {
            return Err("invalid_ping");
        }
        self.echoed = Some(Instant::now());
        Ok(())
    }
}

/// Whether a channel is set up exactly the way a player's client does.
fn is_like_a_players(channel: &ChannelConfig) -> bool {
    let unreliable = channel.label == UNRELIABLE_CHANNEL_LABEL;
    let reliability = if unreliable { Reliability::MaxRetransmits { retransmits: 0 } } else { Reliability::Reliable };
    channel.ordered != unreliable && channel.reliability == reliability && channel.protocol.is_empty()
}

/// Where the provider says its check comes from.
struct Claimed {
    endpoint: SocketAddr,
    /// Whether that is an address it holds itself.
    host: bool,
}

/// Reads the offer of a check, which leaves nothing open.
fn offered(offer: &str, family: Family) -> Option<Claimed> {
    if offer.len() > MAX_OFFER_BYTES || offer.contains('\0') || offer.replace("\r\n", "").contains('\r') {
        return None;
    }
    let lines: Vec<&str> = offer.lines().filter(|line| !line.is_empty()).collect();
    let one = |prefix: &str| only(&lines, prefix);
    let media = one("m=").filter(|media| is_data_channel_section(media))?;
    let port: u32 = media.split(' ').nth(1)?.parse().ok()?;
    let valid = (1..=65535).contains(&port)
        && one("a=group:") == Some("BUNDLE 0")
        && one("a=mid:") == Some("0")
        && one("a=setup:") == Some("actpass")
        && one("a=sctp-port:") == Some("5000")
        && one("a=max-message-size:") == Some("262144")
        && one("a=fingerprint:").is_some_and(is_fingerprint)
        && !lines.iter().any(|line| line.starts_with("a=ice-lite") || line.starts_with("a=identity:"))
        && lines.iter().filter(|line| **line == "a=end-of-candidates").count() == 1;
    let ufrag = one("a=ice-ufrag:")?;
    let fields: Vec<&str> = one("a=candidate:")?.split(' ').collect();
    if !valid || !(8..=20).contains(&fields.len()) || !fields.len().is_multiple_of(2) {
        return None;
    }
    let host = fields[7] == "host";
    let port: u16 = fields[5].parse().ok().filter(|port| *port != 0 && is_number(fields[5], 5))?;
    let valid = super::admission::is_ice_text(fields[0], 1..=32)
        && fields[1] == "1"
        && fields[2].eq_ignore_ascii_case("udp")
        && is_number(fields[3], 10)
        && fields[3].parse::<u32>().is_ok()
        && fields[6] == "typ"
        && (host || fields[7] == "srflx");
    let mut extensions = HashSet::new();
    let known = fields[8..].chunks(2).all(|extension| {
        let (name, value) = (extension[0], extension[1]);
        let expected = match name {
            "raddr" => !host && address(value, family).is_some(),
            "rport" => !host && is_number(value, 5) && value.parse::<u16>().is_ok_and(|port| port != 0),
            "ufrag" => value == ufrag,
            "generation" | "network-id" | "network-cost" => is_number(value, 10) && value.parse::<u32>().is_ok(),
            _ => false,
        };
        expected && extensions.insert(name)
    });
    if !valid || !known || extensions.contains("raddr") != extensions.contains("rport") {
        return None;
    }
    Some(Claimed { endpoint: SocketAddr::new(address(fields[4], family)?, port), host })
}

/// Reads an address of one family, written the way of that family.
fn address(text: &str, family: Family) -> Option<IpAddr> {
    match family {
        Family::V4 => text.parse().ok().map(IpAddr::V4),
        Family::V6 => {
            let address: Ipv6Addr = text.parse().ok().filter(|_| !text.contains('.'))?;
            address.to_ipv4_mapped().is_none().then_some(IpAddr::V6(address))
        }
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/admission/NativeDiagnosticHostTest.java
/// Ported from: org/cloudburstmc/netty/signaling/admission/NativeDiagnosticConfigurationTest.java
/// Ported from: org/cloudburstmc/netty/signaling/diagnostic/NativeAssistedDiagnosticTest.java
/// Ported from: org/cloudburstmc/netty/signaling/diagnostic/DiagnosticCodecTest.java
#[cfg(test)]
mod tests {
    use serde_json::Value;
    use tokio::time::timeout;

    use super::super::admission::{audience, AdmissionKey, AdmissionKeys};
    use super::super::issuing::{answering_with, TestKey};
    use super::super::profile::Versions;
    use super::super::testing::{assisted_join, fixture, Arrivals};
    use super::*;
    use crate::network::nethernet::tests::{eventually, Dialer, Player, SOON};

    const CANDIDATES: u64 = 3;

    fn versions(candidates: u64) -> SharedVersions {
        Arc::new(Mutex::new(Versions { candidates, publication: 1, open: true }))
    }

    /// Lets the provider check everything this host has.
    fn allow(arrivals: &Arrivals) -> (Target, SharedVersions) {
        let versions = versions(CANDIDATES);
        let own = Target::Endpoint(arrivals.host.mux.hosts()[0]);
        arrivals.host.diagnostics.allow(Policy {
            instance_id: "host_01".to_owned(),
            generation: 7,
            targets: [own, Target::Assisted(Family::V4), Target::Assisted(Family::V6)].into(),
            candidates: CANDIDATES,
            versions: versions.clone(),
            expires_at: unix_millis() + 60_000,
        });
        (own, versions)
    }

    /// An offer the way a prober writes it.
    fn offer(dialer: &mut Dialer) -> String {
        let offer = dialer.offer("typ host").replace("a=mid:0\r\n", "a=group:BUNDLE 0\r\na=mid:0\r\n");
        offer + "a=end-of-candidates\r\n"
    }

    fn frame(kind: u8, attempt: [u8; 16]) -> Vec<u8> {
        [&FRAME_START[..], &[kind, 0], &attempt, &[9; 32]].concat()
    }

    async fn prober(arrivals: &Arrivals, key: &TestKey, target: (Target, u64), attempt: [u8; 16]) -> Player {
        let mut dialer = Dialer::new(&format!("{}:0", bracketed(arrivals))).await;
        let offer = offer(&mut dialer);
        let side = key.check(&arrivals.host, &offer, attempt, target, 20_000);
        dialer.connect(&answering_with(&side, &arrivals.host.identity.fingerprint, &arrivals.host.mux.hosts()))
    }

    fn bracketed(arrivals: &Arrivals) -> String {
        let own = arrivals.host.mux.hosts()[0].ip();
        if own.is_ipv6() {
            format!("[{own}]")
        } else {
            own.to_string()
        }
    }

    fn active(arrivals: &Arrivals) -> usize {
        arrivals.host.diagnostics.state().active.len()
    }

    #[tokio::test]
    async fn a_check_gets_its_message_echoed_and_never_becomes_a_player() {
        for bind in ["127.0.0.1:0", "[::1]:0"] {
            let arrivals = Arrivals::open(bind);
            let key = TestKey::installed(&arrivals.host);
            let (own, _) = allow(&arrivals);
            let mut prober = prober(&arrivals, &key, (own, CANDIDATES), [5; 16]).await;
            prober.sender.send(frame(PING, [5; 16])).unwrap();
            let echo = timeout(SOON, prober.received.recv()).await.unwrap().unwrap();
            assert_eq!(echo, frame(PONG, [5; 16]));
            assert_eq!(active(&arrivals), 1);
            // The provider stays longer than it has to
            eventually("the check is over", || active(&arrivals) == 0).await;
            assert_eq!(arrivals.host.take_events(9), [], "nothing about it is reported");
            assert!(arrivals.host.has_room());
        }
    }

    #[tokio::test]
    async fn only_what_was_allowed_gets_checked() {
        let arrivals = Arrivals::open("127.0.0.1:0");
        let key = TestKey::installed(&arrivals.host);
        let own = arrivals.host.mux.hosts()[0];
        let elsewhere = Target::Endpoint(SocketAddr::new(own.ip(), 1));
        let answered_within = async |longest, target, attempt| {
            let mut prober = prober(&arrivals, &key, target, attempt).await;
            let _ = prober.sender.send(frame(PING, attempt));
            timeout(longest, prober.received.recv()).await.is_ok_and(|echo| echo.is_some())
        };
        // An answer that never comes is waited for in vain, so only the one that has to come gets much time
        let answered = async |target, attempt| answered_within(Duration::from_millis(700), target, attempt).await;
        assert!(!answered((Target::Endpoint(own), CANDIDATES), [1; 16]).await, "nothing is allowed yet");
        let (own, versions) = allow(&arrivals);
        let (other, assisted, old, good) = tokio::join!(
            answered((elsewhere, CANDIDATES), [2; 16]),
            answered((Target::Assisted(Family::V4), CANDIDATES), [3; 16]),
            answered((own, CANDIDATES - 1), [4; 16]),
            answered_within(SOON, (own, CANDIDATES), [5; 16]),
        );
        assert_eq!((other, assisted, old, good), (false, false, false, true));
        assert!(!answered((own, CANDIDATES), [5; 16]).await, "a check runs once");
        versions.lock().unwrap().candidates += 1;
        assert!(!answered((own, CANDIDATES), [6; 16]).await, "the endpoints are others now");
        arrivals.host.diagnostics.withdraw();
        assert!(!answered((own, CANDIDATES), [7; 16]).await);
    }

    #[tokio::test]
    async fn a_check_ends_when_it_is_withdrawn_or_says_something_else() {
        let arrivals = Arrivals::open("127.0.0.1:0");
        let key = TestKey::installed(&arrivals.host);
        let (own, _) = allow(&arrivals);
        let talking = prober(&arrivals, &key, (own, CANDIDATES), [1; 16]).await;
        talking.sender.send(frame(PING, [2; 16])).unwrap();
        let silent = prober(&arrivals, &key, (own, CANDIDATES), [3; 16]).await;
        eventually("both arrived", || arrivals.host.diagnostics.state().used.len() == 2).await;
        eventually("the wrong message ends it", || active(&arrivals) == 1).await;
        let source = *arrivals.host.diagnostics.state().active.iter().next().unwrap();
        assert_eq!(source, silent.address);
        arrivals.host.keys.install(vec![TestKey::new("K001").0]).unwrap();
        eventually("its key is gone", || active(&arrivals) == 0).await;
    }

    #[tokio::test]
    async fn checks_never_take_more_than_their_share() {
        let arrivals = Arrivals::open("127.0.0.1:0");
        let key = TestKey::installed(&arrivals.host);
        let (own, _) = allow(&arrivals);
        let mut probers = Vec::new();
        for attempt in 0..5 {
            probers.push(prober(&arrivals, &key, (own, CANDIDATES), [attempt; 16]).await);
        }
        eventually("four checks", || active(&arrivals) == 4).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(arrivals.host.diagnostics.state().used.len(), 4);
    }

    #[tokio::test]
    async fn the_way_of_players_with_help_is_checked_as_well() {
        let arrivals = Arrivals::open("127.0.0.1:0");
        let key = TestKey::installed(&arrivals.host);
        let host = &arrivals.host;
        allow(&arrivals);
        let target = (Target::Assisted(Family::V4), CANDIDATES);
        let help = Assistance { public: [(Family::V4, host.mux.hosts()[0])].into(), servers: HashMap::new() };
        let mut dialer = Dialer::new("127.0.0.1:0").await;
        let offer = offer(&mut dialer);
        let expires_at = (unix_millis() + 20_000) / 1000 * 1000;
        let ask = |attempt: [u8; 16], change: &dyn Fn(&mut Value)| {
            let ttl = expires_at - unix_millis() / 1000 * 1000;
            let side = key.check(host, &offer, attempt, target, ttl);
            let mut join = assisted_join(host, &hex(&attempt), &offer, None, &side, expires_at);
            change(&mut join);
            AssistedJoin::read(&join.to_string()).unwrap()
        };
        let always: IsCurrent = Arc::new(|| true);
        let changes: [&dyn Fn(&mut Value); 6] = [
            &|join| join["generation"] = 8.into(),
            &|join| join["instanceId"] = "host_02".into(),
            &|join| join["id"] = "0".repeat(32).into(),
            &|join| join["localPassword"] = "p".repeat(32).into(),
            &|join| join["expiresAt"] = (expires_at + 1).into(),
            &|join| join["offer"] = (offer.clone() + "a=x\r\n").into(),
        ];
        for change in changes {
            let altered = ask([8; 16], change);
            assert!(host.assist_check(&altered, &help, always.clone()).await.is_err());
        }
        let withdrawn: IsCurrent = Arc::new(|| false);
        assert!(host.assist_check(&ask([8; 16], &|_| {}), &help, withdrawn).await.is_err());

        let answer = host.assist_check(&ask([9; 16], &|_| {}), &help, always).await.unwrap();
        let mut prober = dialer.connect(&answer);
        prober.sender.send(frame(PING, [9; 16])).unwrap();
        let echo = timeout(SOON, prober.received.recv()).await.unwrap().unwrap();
        assert_eq!(echo, frame(PONG, [9; 16]));
    }

    #[test]
    fn reads_the_tokens_every_implementation_agrees_on() {
        let vectors = fixture("diagnostic-v1");
        let keys = AdmissionKeys::new(audience(vectors["context"]["incarnation"].as_str().unwrap()));
        let (key, now) = (&vectors["key"], vectors["now"].as_u64().unwrap());
        let named = |name: &str| key[name].as_str().unwrap().to_owned();
        let retire_after = key["retireAfter"].as_u64().unwrap();
        keys.install(vec![AdmissionKey { id: named("keyId"), secret: named("secret"), retire_after }]).unwrap();
        for vector in vectors["vectors"].as_array().unwrap() {
            let named = |name: &str| vector[name].as_str().unwrap();
            let claims = &vector["claims"];
            let admission = keys.open(named("localUfrag"), named("remoteUfrag"), now).unwrap();
            assert_eq!(admission.local_password, named("icePwd"));
            assert!(admission.claims.is_diagnostic());
            assert_eq!(hex(&admission.claims.identity_binding), claims["attemptIdHex"]);
            let purpose = Purpose::read(&admission.claims).unwrap();
            assert_eq!(purpose.candidates, claims["candidateRevision"].as_u64().unwrap());
            assert_eq!(purpose.family.number(), claims["family"].as_u64().unwrap() as u8);
            assert_eq!(purpose.offer_digest[..], Sha256::digest(named("offer"))[..]);
            let assisted = claims["profile"] == 2;
            match purpose.target {
                Target::Endpoint(endpoint) => {
                    assert_eq!(endpoint.port(), claims["targetPort"].as_u64().unwrap() as u16);
                }
                Target::Assisted(family) => assert_eq!(family, purpose.family),
            }
            assert_eq!(matches!(purpose.target, Target::Assisted(_)), assisted);
            assert!(offered(named("offer"), purpose.family).is_some(), "{}", named("name"));
        }
    }

    #[test]
    fn offers_leave_nothing_open() {
        let vectors = fixture("diagnostic-v1");
        let offer = vectors["vectors"][0]["offer"].as_str().unwrap();
        for (from, to) in [
            ("a=mid:0", "a=mid:0\r\na=ice-lite"),
            ("a=mid:0", "a=mid:0\r\na=identity:x"),
            ("a=mid:0", "a=mid:1"),
            ("BUNDLE 0", "BUNDLE 1"),
            ("application 9", "application 0"),
            ("application 9", "application 65536"),
            ("a=end-of-candidates\r\n", ""),
            ("a=setup:actpass", "a=setup:active"),
            ("typ host", "typ relay"),
            ("typ host", "typ srflx raddr 10.0.0.1"),
            ("typ host", "typ host raddr 10.0.0.1 rport 1"),
            ("generation 0", "generation 0 generation 0"),
            ("generation 0", "tcptype active"),
            ("198.51.100.2", "198.51.100.02"),
            ("198.51.100.2", "2001:db8::1"),
            ("40000", "0"),
            ("\r\ns=-", "\rs=-"),
        ] {
            let altered = offer.replace(from, to);
            assert_ne!(altered, offer);
            assert!(offered(&altered, Family::V4).is_none(), "{from} -> {to}");
        }
        let reflexive = offer.replace("typ host", "typ srflx raddr 10.0.0.1 rport 40000");
        assert!(offered(&reflexive, Family::V4).is_some_and(|claimed| !claimed.host));
        assert!(offered(offer, Family::V6).is_none());
        assert!(address("::ffff:203.0.113.8", Family::V6).is_none());
        assert!(address("::ffff:cb00:7108", Family::V6).is_none());
    }

    #[test]
    fn frames_are_the_ones_every_implementation_agrees_on() {
        let vectors = fixture("diagnostic-exchange-v1");
        let bytes = |value: &Value| -> Vec<u8> {
            let text = value.as_str().unwrap();
            (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap()).collect()
        };
        let attempt = bytes(&vectors["attemptIdHex"]);
        for frame in vectors["frames"].as_array().unwrap() {
            let kind = frame["kind"].as_u64().unwrap() as u8;
            let written = [&FRAME_START[..], &[kind, 0], &attempt, &bytes(&frame["payloadHex"])].concat();
            assert_eq!(written, bytes(&frame["frameHex"]));
        }
    }
}
