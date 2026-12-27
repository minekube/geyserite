//! A NetherNet client, for tests that need the other end of a real connection.
//!
//! Signals over HTTP as retail clients do. The connection itself runs in the same [`Peer`] as on
//! the server, which only cares about who opened the data channels when it closes them.

use std::collections::HashMap;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use p384::ecdsa::SigningKey;
use str0m::channel::{ChannelConfig, Reliability};
use str0m::config::{DtlsVersion, Fingerprint};
use str0m::{Candidate, IceCreds, Rtc};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::timeout;

use super::address::{AddressSource, SourcedAddress};
use super::dtls;
use super::identity::{Claims, OperatorIdentity, TransportIdentityBinding};
use super::mux::{local_side, UdpMux};
use super::peer::{Joining, Peer};
use super::sdp::{endpoint_of, Answer, Offer};
use super::transport::Link;
use super::{MAX_ADVERTISED_MESSAGE_SIZE, MAX_QUEUED_BYTES, RELIABLE_CHANNEL_LABEL, UNRELIABLE_CHANNEL_LABEL};
use crate::network::{Connection, ConnectionError, IpRangeSet};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// Joins the server whose signaling listens at `server`, as the player that `claims` name and `key` belongs to.
pub(in crate::network) async fn connect(
    server: SocketAddr,
    key: &SigningKey,
    claims: &Claims,
) -> Result<Connection, ConnectionError> {
    let mux = UdpMux::bind((Ipv4Addr::UNSPECIFIED, 0).into(), IpRangeSet::default())?;
    // On one machine the loopback address always works. The others can be up to a firewall or a VPN.
    let same_machine = server.ip().is_loopback();
    let hosts = if same_machine { vec![SocketAddr::new(server.ip(), mux.port())] } else { mux.hosts() };
    let local = local_side(&hosts, mux.port());
    let credentials = IceCreds::new();
    let config = Rtc::builder()
        .clear_codecs()
        .set_dtls_version(DtlsVersion::Dtls12)
        .set_local_ice_credentials(credentials.clone())
        .set_sctp_max_message_size(MAX_ADVERTISED_MESSAGE_SIZE as u32)
        .set_sctp_max_buffered_amount(MAX_QUEUED_BYTES * 2);
    let (mut rtc, unsent) = dtls::build(config, Instant::now());
    for side in &local {
        rtc.add_local_candidate(Candidate::host(*side, "udp").map_err(refused)?);
    }
    let fingerprint = rtc.direct_api().local_dtls_fingerprint().bytes.clone();
    let offer = Answer {
        session_id: rand::random(),
        fingerprint: &fingerprint,
        mid: "0",
        // Whoever opens the association numbers their channels like the active side, so this has to be it
        dtls_active: true,
        ice_ufrag: &credentials.ufrag,
        ice_pwd: &credentials.pass,
        hosts: &hosts,
    }
    .write();
    let identity = OperatorIdentity::of_player(key.clone(), claims);
    let public_key = identity.public_key();
    let answer = signal(server, &identity.with_assertion(&offer).map_err(refused)?).await?;

    let theirs = Offer::parse(&answer).map_err(refused)?;
    let mut candidates: HashMap<_, _> =
        theirs.candidates.iter().filter_map(|candidate| endpoint_of(candidate)).collect();
    if same_machine {
        candidates = candidates.into_iter().map(|(at, kind)| (SocketAddr::new(server.ip(), at.port()), kind)).collect();
        for at in candidates.keys() {
            rtc.add_remote_candidate(Candidate::host(*at, "udp").map_err(refused)?);
        }
    } else {
        for candidate in &theirs.candidates {
            rtc.add_remote_candidate(Candidate::from_sdp_string(candidate).map_err(refused)?);
        }
    }
    let mut api = rtc.direct_api();
    api.set_ice_controlling(true);
    api.set_remote_ice_credentials(IceCreds { ufrag: theirs.ice_ufrag, pass: theirs.ice_pwd });
    let (hash_func, bytes) = theirs.fingerprint;
    api.set_remote_fingerprint(Fingerprint { hash_func, bytes });
    api.start_dtls(theirs.dtls_active).map_err(refused)?;
    api.start_sctp(true);
    api.create_data_channel(ChannelConfig { label: RELIABLE_CHANNEL_LABEL.to_owned(), ..Default::default() });
    api.create_data_channel(ChannelConfig {
        label: UNRELIABLE_CHANNEL_LABEL.to_owned(),
        ordered: false,
        reliability: Reliability::MaxRetransmits { retransmits: 0 },
        ..Default::default()
    });

    let (route, datagrams) = mux.register(&credentials.ufrag);
    let (accepted, mut connected) = mpsc::channel(1);
    let joining = Joining {
        player: None,
        binding: TransportIdentityBinding::to_player(public_key),
        signaled: SourcedAddress { address: server, source: AddressSource::Signaling, via: None },
        prefer_proxied: false,
        candidates,
        turn_relays: Vec::new(),
        handshake_timeout: CONNECT_TIMEOUT,
        ticket: None,
    };
    let peer = Peer::new(Link { rtc, names: None, unsent }, route, datagrams, local, joining, accepted);
    let port = mux.port();
    let dispatch = tokio::spawn(Arc::clone(&mux).dispatch());
    tokio::spawn(async move {
        let _ = peer.run(port).await;
        dispatch.abort();
    });
    timeout(CONNECT_TIMEOUT, connected.recv())
        .await
        .map_err(|_| ConnectionError::Timeout)?
        .ok_or(ConnectionError::Closed)
}

/// Sends the offer and returns the answer.
async fn signal(server: SocketAddr, offer: &str) -> Result<String, ConnectionError> {
    let mut stream = TcpStream::connect(server).await?;
    let request = format!(
        "POST /v1/join/{} HTTP/1.1\r\nHost: {server}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{offer}",
        rand::random::<u32>(),
        offer.len()
    );
    stream.write_all(request.as_bytes()).await?;
    let mut response = String::new();
    timeout(CONNECT_TIMEOUT, stream.read_to_string(&mut response)).await.map_err(|_| ConnectionError::Timeout)??;
    let status = response.lines().next().unwrap_or_default();
    let (_, answer) = response.split_once("\r\n\r\n").ok_or_else(|| refused("there is no response"))?;
    if !status.starts_with("HTTP/1.1 200") {
        return Err(refused(format!("signaling answered {status}: {answer}")));
    }
    Ok(answer.to_owned())
}

fn refused(reason: impl std::fmt::Display) -> ConnectionError {
    ConnectionError::InvalidPacket(format!("could not join over NetherNet: {reason}"))
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use p384::elliptic_curve::Generate;

    use super::super::identity::tests::claims_of;
    use super::super::tests::{config, SOON};
    use super::super::NetherNetListener;
    use super::*;

    #[tokio::test]
    async fn both_ends_talk_and_the_login_key_is_bound() {
        let mut server = NetherNetListener::bind(config()).await.unwrap();
        let key = SigningKey::generate();
        let claims = claims_of(&key).as_object().unwrap().clone();
        let public_key = claims["cpk"].as_str().unwrap();
        let client = connect(server.signaling_address(), &key, &claims).await.unwrap();
        let connection = timeout(SOON, server.accept()).await.unwrap().unwrap();
        connection.verify_transport_identity(public_key).unwrap();

        let large = Bytes::from(vec![7; 300_000]);
        for (from, to) in [(&client, &connection), (&connection, &client)] {
            from.send_raw(large.clone()).await.unwrap();
            assert_eq!(timeout(SOON, to.recv_raw()).await.unwrap().unwrap(), std::slice::from_ref(&large));
        }
        client.close().await;
        assert!(timeout(SOON, connection.recv_raw()).await.unwrap().is_err());
    }
}
