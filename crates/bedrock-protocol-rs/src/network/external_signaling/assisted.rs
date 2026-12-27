//! Helping a player to connect: this host opens its side as well, so that packets of both get
//! through whatever is between them, and says where it is right now.
//!
//! Ported from: org/cloudburstmc/netty/signaling/admission/NativeAdmissionServerChannel.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/external-signaling/src/main/java/org/cloudburstmc/netty/signaling/admission/NativeAdmissionServerChannel.java

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use str0m::config::Fingerprint;
use str0m::{Candidate, IceCreds};
use tracing::debug;

use super::announcer::Assistance;
use super::control::AssistedJoin;
use super::host::{Event, Host, Player};
use super::profile::Family;
use super::unix_millis;
use crate::network::nethernet::{
    answer_from, answering, endpoint_of, scope, Link, Offer, Parties, Scope, SourcedAddress, TransportIdentityBinding,
};

/// The most a provider lets a player wait.
const MAX_WAIT: Duration = Duration::from_secs(30);
/// How long asking a STUN server for this host's address may take.
const MAX_DISCOVERY: Duration = Duration::from_secs(15);

/// Whether what the join was asked for still holds: the registration, this host and its key.
pub(super) type IsCurrent = Arc<dyn Fn() -> bool + Send + Sync>;

/// Lets a player in who has not sent anything yet, and returns the answer to their offer.
pub(super) async fn assist(
    host: &Arc<Host>,
    join: &AssistedJoin,
    help: &Assistance,
    is_current: IsCurrent,
) -> Result<String, String> {
    let now = unix_millis();
    let wait = Duration::from_millis(join.expires_at.saturating_sub(now));
    if wait.is_zero() || wait > MAX_WAIT {
        return Err("Assisted deadline".to_owned());
    }
    let expires = Instant::now() + wait;
    let login = join.login.ok_or("Diagnostic purpose requires diagnostic gate")?;
    let (offer, candidates) = join.transport()?;
    let place = host.assisted.clone().try_acquire_owned();
    let place =
        place.ok().filter(|_| is_current() && host.identity.fingerprint.eq_ignore_ascii_case(&join.host_fingerprint));
    let place = place.ok_or("Assisted admission unavailable")?;
    let reservation = host.reserve(join.id.as_str().into(), join.expires_at, candidates[0], now)?;

    let start = async {
        let (endpoint, kind) = own_candidate(host, &candidates, help, expires).await?;
        if !is_current() || Instant::now() >= expires || host.mux.is_registered(&join.local_ufrag) {
            return Err("Assisted peer retired".to_owned());
        }
        let link = connecting(host, join, &offer, &offer.candidates)?;
        Ok((link, answer_from(&own_side(join), &host.identity.fingerprint, endpoint, kind)))
    };
    let (link, answer) = match start.await {
        Ok(started) => started,
        Err(error) => {
            host.report(&reservation.ticket, Event::FAILED, "assisted_answer_failed", None);
            return Err(error);
        }
    };
    let ticket = reservation.ticket.clone();
    let reporting = host.clone();
    let is_player = move |key: &_| *key == login && is_current() && Instant::now() < expires;
    host.start(Player {
        link,
        ufrag: &join.local_ufrag,
        binding: TransportIdentityBinding::new(is_player),
        // The offer only says where the client claims to be
        signaled: SourcedAddress::unknown(),
        candidates: offer.candidates.iter().filter_map(|candidate| endpoint_of(candidate)).collect(),
        turn_relays: offer.relays,
        expires,
        reservation,
        on_open: Box::new(move || {
            drop(place);
            reporting.report(&ticket, Event::SEEN, "assisted_ice_dtls_established", None);
        }),
    });
    Ok(answer)
}

fn own_side(join: &AssistedJoin) -> IceCreds {
    IceCreds { ufrag: join.local_ufrag.clone(), pass: join.local_password.clone() }
}

/// This side of the connection, which checks these candidates of the client.
pub(super) fn connecting(
    host: &Host,
    join: &AssistedJoin,
    offer: &Offer,
    candidates: &[String],
) -> Result<Link, String> {
    let (hash_func, bytes) = offer.fingerprint.clone();
    let parties = Parties {
        local: own_side(join),
        certificate: Some(host.identity.certificate.clone()),
        remote: IceCreds { ufrag: offer.ice_ufrag.clone(), pass: offer.ice_pwd.clone() },
        fingerprint: Fingerprint { hash_func, bytes },
        dtls_active: true,
    };
    let mut link = answering(&host.sides(), parties)?;
    for candidate in candidates {
        match Candidate::from_sdp_string(candidate) {
            Ok(candidate) => link.rtc.add_remote_candidate(candidate),
            Err(error) => debug!("Ignoring a candidate of an assisted player: {error}"),
        }
    }
    Ok(link)
}

/// Where the client reaches this host: at an address of its own, or else at the one a STUN server
/// sees right now.
pub(super) async fn own_candidate(
    host: &Host,
    client: &[SocketAddr],
    help: &Assistance,
    expires: Instant,
) -> Result<(SocketAddr, &'static str), String> {
    let mut families: Vec<Family> = Vec::new();
    for endpoint in client {
        let family = Family::of(endpoint.ip());
        if !families.contains(&family) {
            families.push(family);
        }
    }
    let find = |known: &HashMap<Family, SocketAddr>| families.iter().find_map(|family| known.get(family).copied());
    let usable = |endpoint: SocketAddr| {
        let scope = scope(endpoint.ip());
        let usable = scope == Scope::Public || scope == Scope::Loopback && host.mux.is_loopback();
        (usable && endpoint.port() != 0).then_some(endpoint)
    };
    let refused = "Assisted discovery requires an eligible numeric endpoint";
    if let Some(own) = find(&help.public) {
        return Ok((usable(own).ok_or(refused)?, "host"));
    }
    let server = find(&help.servers).ok_or("No eligible assisted discovery endpoint")?;
    let server = usable(server).ok_or(refused)?;
    let deadline = expires.min(Instant::now() + MAX_DISCOVERY);
    let mapped = tokio::time::timeout_at(deadline.into(), host.mux.mapped_address(server)).await;
    let mapped = mapped.ok().flatten().ok_or("Assisted gathering expired")?;
    let same_family = mapped.is_ipv4() == server.is_ipv4();
    Ok((usable(mapped).filter(|_| same_family).ok_or(refused)?, "srflx"))
}

/// Ported from: org/cloudburstmc/netty/signaling/admission/NativeAssistedAdmissionTest.java
/// Ported from: org/cloudburstmc/netty/signaling/admission/NativeAssistedMuxTest.java
/// Ported from: org/cloudburstmc/netty/signaling/admission/NativeAssistedTurnAddressTest.java
#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use tokio::time::timeout;

    use super::super::admission::issuing::Credentials;
    use super::super::issuing::TestKey;
    use super::super::testing::{assisted_join, Arrivals};
    use super::*;
    use crate::network::nethernet::tests::{stun_server, Dialer, SOON};
    use crate::network::nethernet::{AddressSource, IdentityPublicKey, OperatorIdentity};

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn join(arrivals: &Arrivals, id: &str, offer: &str, login: IdentityPublicKey, wait: u64) -> AssistedJoin {
        let side = Credentials { ufrag: format!("host{id}"), password: "p".repeat(32) };
        let join = assisted_join(&arrivals.host, id, offer, Some(login), &side, unix_millis() + wait);
        AssistedJoin::read(&join.to_string()).unwrap()
    }

    fn at_home(arrivals: &Arrivals) -> Assistance {
        let own = arrivals.host.mux.hosts()[0];
        Assistance { public: [(Family::of(own.ip()), own)].into(), servers: HashMap::new() }
    }

    fn always() -> IsCurrent {
        Arc::new(|| true)
    }

    #[tokio::test]
    async fn a_player_who_needs_help_gets_in_over_both_families() {
        for bind in ["127.0.0.1:0", "[::1]:0"] {
            let mut arrivals = Arrivals::open(bind);
            let login = OperatorIdentity::generate("player").public_key();
            let mut dialer = Dialer::new(bind).await;
            let address = dialer.address;
            let join = join(&arrivals, ID, &dialer.offer("typ relay raddr 0.0.0.0 rport 0"), login, 20_000);
            let answer = assist(&arrivals.host, &join, &at_home(&arrivals), always()).await.unwrap();
            assert!(answer.contains("a=setup:active\r\n"), "{answer}");
            assert!(answer.ends_with(" typ host\r\na=end-of-candidates\r\n"), "{answer}");
            assert_eq!(answer.matches("a=candidate:").count(), 1);

            let mut player = dialer.connect(&answer);
            let connection = arrivals.accept().await;
            let (signaled, reported) = connection.nethernet_addresses().unwrap();
            assert_eq!(signaled.source, AddressSource::Unknown, "an offer proves nothing");
            assert_eq!((reported.address, reported.source), (address, AddressSource::Turn));
            connection.send_raw(bytes::Bytes::from_static(b"welcome")).await.unwrap();
            assert_eq!(timeout(SOON, player.received.recv()).await.unwrap().unwrap(), b"\0\x07welcome");
            assert_eq!(connection.verify_transport_identity(&login.to_base64()), Ok(()));

            let told: Vec<_> =
                arrivals.host.take_events(9).into_iter().map(|e| (e.stage, e.reason, e.remote)).collect();
            assert_eq!(
                told,
                [
                    ("ticket.ice_seen", "assisted_ice_dtls_established", None),
                    ("ticket.data_channels_open", "both_channels_open", Some(address)),
                ]
            );
            assert_eq!(&**connection.nethernet_ticket().unwrap(), ID);
        }
    }

    #[tokio::test]
    async fn a_host_without_a_public_address_asks_for_the_one_of_now() {
        let arrivals = Arrivals::open("127.0.0.1:0");
        let server = stun_server("93.184.216.34:4000".parse().unwrap()).await;
        let help = Assistance { public: HashMap::new(), servers: [(Family::V4, server)].into() };
        let login = OperatorIdentity::generate("player").public_key();
        let mut dialer = Dialer::new("127.0.0.1:0").await;
        let asked = join(&arrivals, ID, &dialer.offer("typ host"), login, 20_000);
        let answer = assist(&arrivals.host, &asked, &help, always()).await.unwrap();
        assert!(answer.contains("\r\na=candidate:1 1 UDP 2130706431 93.184.216.34 4000 typ srflx\r\n"), "{answer}");

        // There is no server of the player's family
        let help = Assistance { servers: [(Family::V6, server)].into(), ..help };
        let mut other = Dialer::new("127.0.0.1:0").await;
        let failing = join(&arrivals, &ID.replace('0', "1"), &other.offer("typ host"), login, 20_000);
        assert!(assist(&arrivals.host, &failing, &help, always()).await.is_err());
        let failed = arrivals.host.take_events(9);
        assert_eq!((failed[0].stage, failed[0].reason), ("ticket.failed", "assisted_answer_failed"));
    }

    #[tokio::test]
    async fn help_ends_with_what_it_was_asked_for() {
        let mut arrivals = Arrivals::open("127.0.0.1:0");
        TestKey::installed(&arrivals.host);
        let host = arrivals.host.clone();
        let help = at_home(&arrivals);
        let login = OperatorIdentity::generate("player").public_key();
        let mut dialer = Dialer::new("127.0.0.1:0").await;
        let offer = dialer.offer("typ host");

        let refused = async |change: &dyn Fn(&mut AssistedJoin), is_current| {
            let mut join = join(&arrivals, ID, &offer, login, 20_000);
            change(&mut join);
            assist(&host, &join, &help, is_current).await.unwrap_err()
        };
        assert_eq!(refused(&|join| join.expires_at = 1, always()).await, "Assisted deadline");
        assert_eq!(refused(&|join| join.expires_at += 20_000, always()).await, "Assisted deadline");
        assert_eq!(refused(&|_| {}, Arc::new(|| false)).await, "Assisted admission unavailable");
        assert!(refused(&|join| join.host_fingerprint = "sha-256 00".to_owned(), always())
            .await
            .contains("unavailable"));

        // It counts until the player logged in
        let current = Arc::new(AtomicBool::new(true));
        let asked = current.clone();
        let still = Arc::new(move || asked.load(Ordering::Relaxed));
        let accepted = join(&arrivals, ID, &offer, login, 20_000);
        let answer = assist(&host, &accepted, &help, still).await.unwrap();
        assert!(assist(&host, &accepted, &help, always()).await.is_err(), "it is used already");
        let _player = dialer.connect(&answer);
        let connection = arrivals.accept().await;
        current.store(false, Ordering::Relaxed);
        assert!(connection.verify_transport_identity(&login.to_base64()).is_err());
    }

    #[tokio::test]
    async fn players_who_never_come_make_room_again() {
        let arrivals = Arrivals::open("127.0.0.1:0");
        let host = &arrivals.host;
        let help = at_home(&arrivals);
        let login = OperatorIdentity::generate("player").public_key();
        // A player has little time, and what is needed for 32 of them can take longer than that. So the
        // others only have their places.
        assert_eq!(host.assisted.available_permits(), 32);
        let others = host.assisted.acquire_many(31).await.unwrap();
        let offers =
            [Dialer::new("127.0.0.1:0").await.offer("typ host"), Dialer::new("127.0.0.1:0").await.offer("typ host")];

        assist(host, &join(&arrivals, ID, &offers[0], login, 1500), &help, always()).await.unwrap();
        assert_eq!(host.assisted.available_permits(), 0);
        let one_more = join(&arrivals, &ID.replace('0', "1"), &offers[1], login, 20_000);
        assert!(assist(host, &one_more, &help, always()).await.is_err());

        // The one who never came has left its place, and the next one gets it
        let place = timeout(SOON, host.assisted.acquire()).await.unwrap();
        let failed = host.take_events(9);
        assert_eq!(failed.iter().map(|it| (it.stage, it.reason)).collect::<Vec<_>>(), [("ticket.failed", "timeout")]);
        drop((place, others));
        assist(host, &one_more, &help, always()).await.unwrap();
    }
}
