//! The NetherNet server: signaling, the shared UDP port, and the clients that got connected.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetServerChannel.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetServerChannel.java

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Instant;

use str0m::config::{DtlsVersion, Fingerprint};
use str0m::{Candidate, IceCreds, Rtc};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::debug;

use super::endpoint::resolve_advertised;
use super::identity::{OperatorIdentity, PlayerIdentity, TokenTrust};
use super::mux::{local_side, UdpMux};
use super::peer::{JoinFailure, Peer};
use super::sdp::{self, Answer, Offer};
use super::signaling::{self, Signaling};
use super::status::ServerStatus;
use super::{MAX_ADVERTISED_MESSAGE_SIZE, MAX_QUEUED_BYTES};
use crate::network::{Connection, ConnectionError};

/// Connected clients nobody has accepted yet.
const ACCEPT_QUEUE: usize = 128;

/// How a NetherNet server is reached and what it says about itself.
pub struct NetherNetConfig {
    /// Where signaling listens over TCP. Port 0 takes a free one.
    pub signaling_address: SocketAddr,
    /// The UDP port every connection shares, on the same address. Port 0 takes a free one.
    pub webrtc_port: u16,
    /// Addresses to announce besides what this host holds, as IP literals or host names, either
    /// with a port. When empty, the address the client typed in is announced as well.
    pub advertised_addresses: Vec<String>,
    pub identity: OperatorIdentity,
    /// Whose tokens may join.
    pub trust: Arc<dyn TokenTrust>,
    /// Answers a ping.
    pub status: Box<dyn Fn(SocketAddr) -> ServerStatus + Send + Sync>,
    /// Told about each client that got an answer and never got connected.
    pub on_join_failed: Box<dyn Fn(JoinFailure) + Send + Sync>,
}

/// Accepts Bedrock clients over NetherNet.
pub struct NetherNetListener {
    accepted: mpsc::Receiver<Connection>,
    signaling_address: SocketAddr,
    webrtc_port: u16,
    advertised: Vec<SocketAddr>,
    tasks: Vec<JoinHandle<()>>,
}

impl NetherNetListener {
    /// Binds both ports and starts answering.
    pub async fn bind(config: NetherNetConfig) -> Result<Self, ConnectionError> {
        let mut advertised = resolve_advertised(&config.advertised_addresses).await?;
        let bound = config.signaling_address.ip();
        if advertised.is_empty() && !bound.is_unspecified() {
            advertised.push(SocketAddr::new(bound, 0));
        }

        let http = signaling::listen(config.signaling_address)
            .map_err(|error| cannot_bind("TCP", config.signaling_address, error))?;
        let http = TcpListener::from_std(http.into())?;
        let signaling_address = http.local_addr()?;
        let media = SocketAddr::new(bound, config.webrtc_port);
        let mux = UdpMux::bind(media).map_err(|error| cannot_bind("UDP", media, error))?;
        let webrtc_port = mux.port();

        // As clients get them, where port 0 stands for the media port
        let mut announced = advertised.clone();
        for address in announced.iter_mut().filter(|address| address.port() == 0) {
            address.set_port(webrtc_port);
        }

        let (accepted_sender, accepted) = mpsc::channel(ACCEPT_QUEUE);
        let answerer = Answerer {
            mux: mux.clone(),
            advertised,
            identity: config.identity,
            accepted: accepted_sender,
            on_join_failed: config.on_join_failed.into(),
        };
        let signaling = Arc::new(Signaling::new(answerer, config.trust, config.status));
        Ok(Self {
            accepted,
            signaling_address,
            webrtc_port,
            advertised: announced,
            tasks: vec![tokio::spawn(mux.dispatch()), tokio::spawn(signaling.serve(http))],
        })
    }

    /// The next client that got connected.
    pub async fn accept(&mut self) -> Result<Connection, ConnectionError> {
        self.accepted.recv().await.ok_or(ConnectionError::Closed)
    }

    /// Where signaling listens over TCP.
    pub fn signaling_address(&self) -> SocketAddr {
        self.signaling_address
    }

    /// The UDP port every connection shares.
    pub fn webrtc_port(&self) -> u16 {
        self.webrtc_port
    }

    /// The configured addresses clients are told. Without any, they get the ones this host holds.
    pub fn advertised(&self) -> &[SocketAddr] {
        &self.advertised
    }

    /// Stops answering clients and frees the ports once the last connection is gone.
    pub fn stop(&mut self) {
        self.accepted.close();
        for task in self.tasks.drain(..) {
            task.abort();
        }
    }
}

impl Drop for NetherNetListener {
    fn drop(&mut self) {
        self.stop();
    }
}

fn cannot_bind(protocol: &str, address: SocketAddr, error: std::io::Error) -> ConnectionError {
    ConnectionError::InvalidAddress(format!("cannot bind {protocol} {address}: {error}"))
}

/// Turns validated offers into connections.
pub(super) struct Answerer {
    mux: Arc<UdpMux>,
    /// Port 0 stands for the media port.
    advertised: Vec<SocketAddr>,
    identity: OperatorIdentity,
    accepted: mpsc::Sender<Connection>,
    on_join_failed: Arc<dyn Fn(JoinFailure) + Send + Sync>,
}

impl Answerer {
    /// The answer to an offer. The connection waits for the client from then on.
    ///
    /// `typed` is the address the client reached signaling at, if it is worth announcing.
    pub fn answer(
        &self,
        offer_sdp: &str,
        player: PlayerIdentity,
        client: SocketAddr,
        typed: Option<SocketAddr>,
    ) -> Result<String, String> {
        let offer = Offer::parse(offer_sdp)?;
        let hosts = self.mux.hosts();
        let local = local_side(&hosts, self.mux.port());
        let credentials = IceCreds::new();

        let mut rtc = Rtc::builder()
            .clear_codecs()
            // What libdatachannel and retail clients speak
            .set_dtls_version(DtlsVersion::Dtls12)
            .set_local_ice_credentials(credentials.clone())
            .set_sctp_max_message_size(MAX_ADVERTISED_MESSAGE_SIZE as u32)
            // The channel gives up at the limit itself, and the countdown bytes come on top
            .set_sctp_max_buffered_amount(MAX_QUEUED_BYTES * 2)
            .build(Instant::now());
        for side in &local {
            rtc.add_local_candidate(Candidate::host(*side, "udp").map_err(|error| error.to_string())?);
        }
        let (hash_func, bytes) = offer.fingerprint;
        let mut api = rtc.direct_api();
        api.set_ice_controlling(false);
        api.set_remote_ice_credentials(IceCreds {
            ufrag: offer.ice_ufrag,
            pass: offer.ice_pwd,
        });
        api.set_remote_fingerprint(Fingerprint { hash_func, bytes });
        api.start_dtls(offer.dtls_active).map_err(|error| error.to_string())?;
        // Clients open the association whichever side opened DTLS
        api.start_sctp(false);
        let fingerprint = api.local_dtls_fingerprint().bytes.clone();

        let gathered = Answer {
            session_id: rand::random(),
            fingerprint: &fingerprint,
            mid: &offer.mid,
            dtls_active: offer.dtls_active,
            ice_ufrag: &credentials.ufrag,
            ice_pwd: &credentials.pass,
            hosts: &hosts,
        }
        .write();
        let mut remote = offer.candidates;
        if !sdp::has_routable_host_candidate(&gathered) {
            remote.extend(sdp::inferred_peer_candidates(offer_sdp, client.ip()));
        }
        for candidate in &remote {
            match Candidate::from_sdp_string(candidate) {
                Ok(candidate) => rtc.add_remote_candidate(candidate),
                Err(error) => debug!("Ignoring a candidate of the client: {error}"),
            }
        }
        let announced = if self.advertised.is_empty() {
            sdp::with_added_endpoints(&gathered, typed.as_slice())
        } else {
            sdp::with_advertised_candidates(&gathered, &self.advertised)
        };
        let answer = self.identity.with_assertion(&announced)?;

        let (route, datagrams) = self.mux.register(&credentials.ufrag);
        let peer = Peer::new(rtc, route, datagrams, local, &player, self.accepted.clone());
        let port = self.mux.port();
        let on_join_failed = self.on_join_failed.clone();
        tokio::spawn(async move {
            if let Some(failure) = peer.run(port, player.name).await {
                on_join_failed(failure);
            }
        });
        Ok(answer)
    }

    /// The endpoint a client typed in, from its Host header, which is what an operator would
    /// otherwise advertise. Only an IP literal a peer could reach.
    ///
    /// When signaling and media share a port number, one forward carries both, so the typed port is
    /// the outside one for media too. Otherwise it is signaling's alone.
    pub fn typed_endpoint(&self, host: &str, signaling_port: u16) -> Option<SocketAddr> {
        let typed = super::endpoint::parse_endpoint(host)?;
        if !self.advertised.is_empty() || !super::endpoint::advertisable(typed.ip()) {
            return None;
        }
        let media = self.mux.port();
        let port = if signaling_port == media && typed.port() != 0 { typed.port() } else { media };
        Some(SocketAddr::new(typed.ip(), port))
    }
}
