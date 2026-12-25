//! The players a provider sends, on the UDP port they arrive at.
//!
//! Nothing is kept for a player before their first packet. That packet names the token, and proves
//! that its sender knows what the provider told them alone.
//!
//! Ported from: org/cloudburstmc/netty/signaling/admission/NativeAdmissionServerChannel.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/admission/NativeAdmissionServerChannel.java
//!
//! Ported from: org/cloudburstmc/netty/signaling/admission/AdmissionGate.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/admission/AdmissionGate.java

use std::collections::{HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use str0m::config::Fingerprint;
use str0m::ice::StunMessage;
use str0m::IceCreds;
use tokio::sync::{mpsc, Semaphore};
use tracing::{debug, warn};

use super::admission::{audience, Admission, AdmissionKeys};
use super::diagnostics::Diagnostics;
use super::host_identity::HostIdentity;
use super::unix_millis;
use crate::network::nethernet::{
    answering, hmac_sha1, local_side, AddressSource, Datagram, Joining, Link, Parties, Peer, SourcedAddress, Ticket,
    TransportIdentityBinding, UdpMux,
};
use crate::network::Connection;

/// Players at once.
const MAX_SESSIONS: usize = 1024;
/// Tokens remembered so that nobody uses one twice.
const MAX_CLAIMS: usize = 8192;
/// Players this host helps to connect at once.
const MAX_ASSISTED: usize = 32;
/// Reports waiting to be fetched.
const MAX_EVENTS: usize = 256;
/// How long a player has from the first packet until both data channels are open.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const WARNING_INTERVAL: Duration = Duration::from_secs(5);

/// How far a join got, for the provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Event {
    pub ticket: Arc<str>,
    pub stage: &'static str,
    pub reason: &'static str,
    /// In milliseconds since 1970.
    pub occurred_at: u64,
    /// Where the player's traffic comes from, once that is certain.
    pub remote: Option<SocketAddr>,
}

impl Event {
    pub const FAILED: &'static str = "ticket.failed";
    pub const OPEN: &'static str = "ticket.data_channels_open";
    pub const SEEN: &'static str = "ticket.ice_seen";

    pub fn to_json(&self) -> Value {
        let mut event = json!({
            "ticketId": *self.ticket,
            "stage": self.stage,
            "reason": self.reason,
            "occurredAt": self.occurred_at,
        });
        if let Some(remote) = self.remote {
            event["remoteAddress"] = remote.ip().to_string().into();
            event["remotePort"] = remote.port().into();
        }
        event
    }
}

#[derive(Default)]
struct Admitted {
    /// The tokens used, with when they are over anyway.
    claims: HashMap<Arc<str>, u64>,
    /// Where the players of now came from.
    sessions: HashSet<SocketAddr>,
    refused_since_warning: usize,
    warned: Option<Instant>,
    accepted: u64,
    /// Attempts to use a token or an address twice.
    replayed: u64,
    /// Players turned away because this host is full or stopping.
    turned_away: u64,
}

pub(super) struct Host {
    pub mux: Arc<UdpMux>,
    pub identity: HostIdentity,
    /// Tells this start of the host from every other one.
    pub incarnation: String,
    pub keys: AdmissionKeys,
    /// One permit for each player this host may help at once.
    pub assisted: Arc<Semaphore>,
    pub diagnostics: Diagnostics,
    accepted: mpsc::Sender<Connection>,
    admitted: Mutex<Admitted>,
    events: Mutex<VecDeque<Event>>,
    dropped_events: AtomicU64,
    /// First packets without a real token.
    invalid: AtomicU64,
    draining: AtomicBool,
}

impl Host {
    /// Takes over every connection on the port that nobody else announced.
    pub fn open(mux: Arc<UdpMux>, identity: HostIdentity, accepted: mpsc::Sender<Connection>) -> Arc<Self> {
        let incarnation = super::admission::hex(&rand::random::<[u8; 16]>());
        let host = Arc::new(Self {
            mux,
            identity,
            keys: AdmissionKeys::new(audience(&incarnation)),
            incarnation,
            assisted: Arc::new(Semaphore::new(MAX_ASSISTED)),
            diagnostics: Diagnostics::default(),
            accepted,
            admitted: Mutex::default(),
            events: Mutex::default(),
            dropped_events: AtomicU64::new(0),
            invalid: AtomicU64::new(0),
            draining: AtomicBool::new(false),
        });
        let arriving = Arc::downgrade(&host);
        host.mux.on_unclaimed(Box::new(move |first| {
            if let Some(host) = arriving.upgrade() {
                host.arrive(first);
            }
        }));
        host
    }

    /// Lets nobody in from now on. Whoever is in stays.
    pub fn drain(&self) {
        self.draining.store(true, Ordering::Release);
    }

    pub fn is_serving(&self) -> bool {
        !self.draining.load(Ordering::Acquire) && !self.accepted.is_closed()
    }

    /// The oldest reports, which are not kept any longer.
    pub fn take_events(&self, most: usize) -> Vec<Event> {
        let mut events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        let taken = events.len().min(most);
        events.drain(..taken).collect()
    }

    pub fn report(&self, ticket: &Arc<str>, stage: &'static str, reason: &'static str, remote: Option<SocketAddr>) {
        let mut events = self.events.lock().unwrap_or_else(PoisonError::into_inner);
        if events.len() < MAX_EVENTS {
            events.push_back(Event { ticket: ticket.clone(), stage, reason, occurred_at: unix_millis(), remote });
        } else {
            self.dropped_events.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// What became of the players so far, for the operator.
    pub fn stats(&self) -> Value {
        let admitted = self.admitted();
        json!({
            "admission": {
                "sessions": admitted.sessions.len(),
                "claims": admitted.claims.len(),
                "invalid": self.invalid.load(Ordering::Relaxed),
                "replayRejected": admitted.replayed,
                "capacityRejected": admitted.turned_away,
                "accepted": admitted.accepted,
            },
            "droppedEvents": self.dropped_events.load(Ordering::Relaxed),
        })
    }

    fn admitted(&self) -> MutexGuard<'_, Admitted> {
        self.admitted.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn has_room(&self) -> bool {
        self.admitted().sessions.len() < MAX_SESSIONS
    }

    /// Looks at the first packet of a connection. Only a real token from its owner has any effect.
    fn arrive(self: &Arc<Self>, first: Datagram) {
        let Ok(check) = StunMessage::parse(&first.contents) else {
            return;
        };
        let Some((local, remote)) = check.split_username() else {
            return;
        };
        let now = unix_millis();
        let admission = self.keys.open(local, remote, now);
        let Some(admission) = admission.filter(|opened| check.verify(opened.local_password.as_bytes(), hmac_sha1))
        else {
            self.invalid.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let ticket = admission.id.clone();
        let (who, taken) = if admission.claims.is_diagnostic() {
            ("check", self.check(admission, first))
        } else {
            ("player", self.let_in(admission, first, now))
        };
        if let Err(reason) = taken {
            debug!("Refused a {who} of the external signaling provider ({ticket}): {reason}");
        }
    }

    fn let_in(self: &Arc<Self>, admission: Admission, first: Datagram, now: u64) -> Result<(), String> {
        let claims = &admission.claims;
        let reservation = self.reserve(admission.id.as_str().into(), claims.expires_at, first.source, now)?;
        let parties = Parties {
            local: IceCreds { ufrag: admission.local_ufrag.clone(), pass: admission.local_password.clone() },
            certificate: Some(self.identity.certificate.clone()),
            remote: IceCreds { ufrag: admission.remote_ufrag.clone(), pass: claims.ice_password.clone() },
            fingerprint: Fingerprint { hash_func: "sha-256".to_owned(), bytes: claims.fingerprint.to_vec() },
            dtls_active: true,
        };
        let expires = Instant::now() + Duration::from_millis(claims.expires_at - now);
        let ufrag = admission.local_ufrag.clone();
        let source = first.source;
        let link = answering(&self.sides(), parties)?;
        let is_player = move |key: &_| Instant::now() < expires && admission.is_for(key);
        self.report(&reservation.ticket, Event::SEEN, "token_and_stun_validated", None);
        self.start(Player {
            link,
            ufrag: &ufrag,
            binding: TransportIdentityBinding::new(is_player),
            signaled: SourcedAddress { address: source, source: AddressSource::NxsAdmission, via: None },
            candidates: HashMap::new(),
            turn_relays: Vec::new(),
            expires,
            reservation,
            on_open: Box::new(|| {}),
        });
        self.mux.deliver(&ufrag, first);
        Ok(())
    }

    /// Where this side of a connection is.
    pub fn sides(&self) -> Vec<SocketAddr> {
        local_side(&self.mux.hosts(), self.mux.port())
    }

    /// Makes sure that a token is used once, and that there is room.
    pub fn reserve(
        self: &Arc<Self>,
        ticket: Arc<str>,
        expires_at: u64,
        source: SocketAddr,
        now: u64,
    ) -> Result<Reservation, String> {
        let mut admitted = self.admitted();
        if !self.is_serving() {
            admitted.turned_away += 1;
            return Err("this host is stopping".to_owned());
        }
        admitted.claims.retain(|_, expires_at| *expires_at > now);
        if admitted.claims.contains_key(&ticket) || admitted.sessions.contains(&source) {
            admitted.replayed += 1;
            return Err("the token or its sender is connected already".to_owned());
        }
        if admitted.sessions.len() >= MAX_SESSIONS || admitted.claims.len() >= MAX_CLAIMS {
            admitted.turned_away += 1;
            admitted.refused_since_warning += 1;
            if admitted.warned.is_none_or(|warned| warned.elapsed() >= WARNING_INTERVAL) {
                warn!(
                    "Pending admission limit reached: pending={}, limit={MAX_SESSIONS}, rejectedSinceLastWarning={}",
                    admitted.sessions.len(),
                    admitted.refused_since_warning
                );
                admitted.refused_since_warning = 0;
                admitted.warned = Some(Instant::now());
            }
            return Err("there is no room".to_owned());
        }
        admitted.claims.insert(ticket.clone(), expires_at);
        admitted.sessions.insert(source);
        admitted.accepted += 1;
        drop(admitted);
        Ok(Reservation { host: self.clone(), ticket, source })
    }

    /// Runs the connection from here on.
    pub fn start(self: &Arc<Self>, player: Player<'_>) {
        let (route, datagrams) = self.mux.register(player.ufrag);
        let reservation = player.reservation;
        let (host, ticket, on_open) = (self.clone(), reservation.ticket.clone(), player.on_open);
        let joining = Joining {
            player: None,
            binding: player.binding,
            signaled: player.signaled,
            prefer_proxied: false,
            candidates: player.candidates,
            turn_relays: player.turn_relays,
            handshake_timeout: HANDSHAKE_TIMEOUT,
            ticket: Some(Ticket {
                id: ticket.clone(),
                expires: player.expires,
                on_open: Box::new(move |remote| {
                    on_open();
                    host.report(&ticket, Event::OPEN, "both_channels_open", Some(remote));
                }),
            }),
        };
        let peer = Peer::new(player.link, route, datagrams, self.sides(), joining, self.accepted.clone());
        let port = self.mux.port();
        tokio::spawn(async move {
            if let Some(failure) = peer.run(port).await {
                let reason = if failure.timed_out() { "timeout" } else { "closed" };
                reservation.host.report(&reservation.ticket, Event::FAILED, reason, None);
            }
        });
    }
}

/// A player about to connect.
pub(super) struct Player<'a> {
    pub link: Link,
    pub ufrag: &'a str,
    pub binding: TransportIdentityBinding,
    pub signaled: SourcedAddress,
    pub candidates: HashMap<SocketAddr, String>,
    pub turn_relays: Vec<SocketAddr>,
    pub expires: Instant,
    pub reservation: Reservation,
    /// Called once both data channels are open.
    pub on_open: Box<dyn FnOnce() + Send>,
}

/// One player's room, free again once this is dropped. Their token stays used.
pub(super) struct Reservation {
    host: Arc<Host>,
    pub ticket: Arc<str>,
    source: SocketAddr,
}

impl Drop for Reservation {
    fn drop(&mut self) {
        self.host.admitted().sessions.remove(&self.source);
    }
}

/// Ported from: org/cloudburstmc/netty/signaling/admission/NativeAdmissionIntegrationTest.java
/// Ported from: org/cloudburstmc/netty/signaling/admission/AdmissionGateTest.java
/// Ported from: org/cloudburstmc/netty/signaling/admission/IdentityBindingTest.java
#[cfg(test)]
mod tests {
    use tokio::time::timeout;

    use super::super::issuing::TestKey;
    use super::super::testing::Arrivals;
    use super::*;
    use crate::network::nethernet::tests::{eventually, Dialer, SOON};
    use crate::network::nethernet::{check, OperatorIdentity};
    use crate::network::DisconnectReason;

    #[tokio::test]
    async fn a_player_joins_with_a_token_and_nothing_else() {
        let mut arrivals = Arrivals::open("127.0.0.1:0").await;
        let key = TestKey::installed(&arrivals.host);
        let login = OperatorIdentity::generate("player").public_key();
        let mut dialer = Dialer::new("127.0.0.1:0").await;
        let address = dialer.address;
        let answer = key.answer(&arrivals.host, &dialer.offer("typ host"), login, 30_000);
        let mut player = dialer.connect(&answer);

        let connection = arrivals.accept().await;
        let (signaled, reported) = connection.nethernet_addresses().unwrap();
        assert_eq!((signaled.address, signaled.source), (address, AddressSource::NxsAdmission));
        assert_eq!((reported.address, reported.source), (address, AddressSource::Ice));
        player.sender.send(b"\0\x05hello".to_vec()).unwrap();
        assert_eq!(&timeout(SOON, connection.recv_raw()).await.unwrap().unwrap()[0][..], b"hello");
        connection.send_raw(bytes::Bytes::from_static(b"welcome")).await.unwrap();
        assert_eq!(timeout(SOON, player.received.recv()).await.unwrap().unwrap(), b"\0\x07welcome");

        let ticket = connection.nethernet_ticket().unwrap().clone();
        let events = arrivals.host.take_events(MAX_EVENTS);
        let told: Vec<_> = events.iter().map(|event| (&event.ticket, event.stage, event.reason, event.remote)).collect();
        assert_eq!(
            told,
            [
                (&ticket, "ticket.ice_seen", "token_and_stun_validated", None),
                (&ticket, "ticket.data_channels_open", "both_channels_open", Some(address)),
            ]
        );
        let open = events[1].to_json();
        assert_eq!((open["remoteAddress"].as_str(), &open["remotePort"]), (Some("127.0.0.1"), &json!(address.port())));

        assert_eq!(connection.verify_transport_identity(&login.to_base64()), Ok(()));
        drop(player.sender);
        assert!(timeout(SOON, connection.recv_raw()).await.unwrap().is_err());
        eventually("the room is free again", || arrivals.host.admitted().sessions.is_empty()).await;
        assert_eq!(arrivals.host.take_events(MAX_EVENTS), [], "leaving is no failure");
        assert_eq!(arrivals.host.admitted().claims.len(), 1, "but the token stays used");
    }

    #[tokio::test]
    async fn a_token_only_carries_the_login_it_was_made_for() {
        let mut arrivals = Arrivals::open("127.0.0.1:0").await;
        let key = TestKey::installed(&arrivals.host);
        let login = OperatorIdentity::generate("player").public_key();
        let other = OperatorIdentity::generate("other").public_key();
        let mut dialer = Dialer::new("127.0.0.1:0").await;
        let answer = key.answer(&arrivals.host, &dialer.offer("typ host"), login, 30_000);
        let _player = dialer.connect(&answer);
        let connection = arrivals.accept().await;
        // A key that is replaced meanwhile still counts for whoever is in already
        arrivals.host.keys.install(Vec::new()).unwrap();
        assert!(connection.verify_transport_identity(&other.to_base64()).unwrap_err().contains("does not match"));
        assert!(connection.verify_transport_identity(&login.to_base64()).unwrap_err().contains("consumed"));
    }

    #[tokio::test]
    async fn whoever_does_not_log_in_before_the_token_is_over_has_to_go() {
        let mut arrivals = Arrivals::open("127.0.0.1:0").await;
        let key = TestKey::installed(&arrivals.host);
        let login = OperatorIdentity::generate("player").public_key();
        let dialers = [Dialer::new("127.0.0.1:0").await, Dialer::new("127.0.0.1:0").await];
        let mut players = Vec::new();
        let mut connections = Vec::new();
        for mut dialer in dialers {
            let answer = key.answer(&arrivals.host, &dialer.offer("typ host"), login, 3000);
            players.push(dialer.connect(&answer));
            connections.push(arrivals.accept().await);
        }
        assert_eq!(connections[1].verify_transport_identity(&login.to_base64()), Ok(()));
        assert!(timeout(SOON, connections[0].recv_raw()).await.unwrap().is_err());
        assert_eq!(connections[0].disconnect_reason(), Some(DisconnectReason::TimedOut));
        assert!(!connections[1].is_closed(), "who logged in stays");
    }

    #[tokio::test]
    async fn only_a_signed_first_packet_of_the_right_client_counts() {
        let arrivals = Arrivals::open("127.0.0.1:0").await;
        let key = TestKey::installed(&arrivals.host);
        let login = OperatorIdentity::generate("player").public_key();
        let dialer = Dialer::new("127.0.0.1:0").await;
        let port = arrivals.host.mux.port();
        let quiet = Duration::from_millis(250);
        let answered = async |request: &[u8], patience| {
            dialer.socket.send_to(request, ("127.0.0.1", port)).await.unwrap();
            let mut response = [0; 2048];
            let answer = async {
                // The host checks the client as well
                while response[..2] != [1, 1] || response[8..20] != request[8..20] {
                    dialer.socket.recv_from(&mut response).await.unwrap();
                }
            };
            timeout(patience, answer).await.is_ok()
        };
        let issued = key.credentials(&arrivals.host, "droppedClient", login, 30_000);
        let unknown_key = format!("NXS1K009{}", &issued.ufrag[8..]);
        for (username, password) in [
            (format!("{}:droppedClient", issued.ufrag), "q".repeat(32)),
            (format!("{unknown_key}:droppedClient"), issued.password.clone()),
            (format!("{}:someoneElse", issued.ufrag), issued.password.clone()),
            ("unknownHostUfrag:droppedClient".to_owned(), issued.password.clone()),
        ] {
            assert!(!answered(&check(&username, &password), quiet).await, "{username}");
        }
        assert!(!answered(&[0; 40], quiet).await);
        assert_eq!(arrivals.host.admitted().claims.len(), 0);

        let request = check(&format!("{}:droppedClient", issued.ufrag), &issued.password);
        assert!(answered(&request, SOON).await, "the forgeries did not use the token up");
        assert!(answered(&request, SOON).await, "a repeated packet belongs to the same connection");
        assert_eq!(arrivals.host.take_events(MAX_EVENTS).len(), 1);

        // The token from elsewhere belongs to the connection it opened, another one from here is refused
        let elsewhere = Dialer::new("127.0.0.1:0").await;
        elsewhere.socket.send_to(&request, ("127.0.0.1", port)).await.unwrap();
        let second = key.credentials(&arrivals.host, "droppedClient", login, 30_000);
        assert!(!answered(&check(&format!("{}:droppedClient", second.ufrag), &second.password), quiet).await);
        eventually("the attempt is counted", || arrivals.host.admitted().replayed > 0).await;
        let admission = json!({
            "sessions": 1, "claims": 1, "invalid": 4, "replayRejected": 1, "capacityRejected": 0, "accepted": 1,
        });
        assert_eq!(arrivals.host.stats(), json!({ "admission": admission, "droppedEvents": 0 }));
    }

    #[tokio::test]
    async fn full_and_stopping_hosts_let_nobody_in() {
        let arrivals = Arrivals::open("127.0.0.1:0").await;
        let host = &arrivals.host;
        let source = |port| SocketAddr::from(([198, 51, 100, 1], port));
        let reserve = |id: usize, expires_at| host.reserve(id.to_string().into(), expires_at, source(id as u16), 1000);
        let sessions: Vec<_> = (0..MAX_SESSIONS).map(|id| reserve(id, 2000).unwrap()).collect();
        assert!(reserve(MAX_SESSIONS, 2000).is_err());
        drop(sessions);
        assert!(reserve(0, 2000).is_err(), "its token was used");
        // Tokens are forgotten once they are over
        assert!(host.reserve("0".into(), 9000, source(0), 2000).is_ok());
        assert_eq!(host.admitted().claims.len(), 1);
        host.drain();
        assert!(host.reserve("new".into(), 9000, source(9), 2000).is_err());
        let admission = &host.stats()["admission"];
        assert_eq!((&admission["capacityRejected"], &admission["accepted"]), (&json!(2), &json!(MAX_SESSIONS + 1)));
    }

    #[tokio::test]
    async fn reports_nobody_fetches_are_counted() {
        let host = Arrivals::open("127.0.0.1:0").await.host.clone();
        for _ in 0..MAX_EVENTS + 3 {
            host.report(&"ticket".into(), Event::SEEN, "token_and_stun_validated", None);
        }
        assert_eq!(host.stats()["droppedEvents"], 3);
        assert_eq!(host.take_events(usize::MAX).len(), MAX_EVENTS);
    }
}
