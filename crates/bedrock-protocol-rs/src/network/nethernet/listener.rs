//! The NetherNet server: signaling, the shared UDP port, and the clients that got connected.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/NetherNetServerChannel.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/main/java/org/cloudburstmc/netty/channel/nethernet/NetherNetServerChannel.java

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use str0m::config::Fingerprint;
use str0m::{Candidate, IceCreds};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::{debug, warn};

use super::address::SourcedAddress;
use super::endpoint::resolve_advertised;
use super::identity::{OperatorIdentity, PlayerIdentity, TokenTrust, TransportIdentityBinding};
use super::mux::{local_side, UdpMux};
use super::peer::{JoinFailure, Joining, Peer};
use super::sdp::{self, Answer, Offer};
use super::signaling::{self, ResponseHeaders, Signaling};
use super::status::ServerStatus;
use super::stun::{self, Discovered, StunServers};
use super::tls::Https;
use super::transport::{answering, Parties};
use crate::network::{Connection, ConnectionError, IpRangeSet};

/// Connected clients nobody has accepted yet.
const ACCEPT_QUEUE: usize = 128;
/// How long a client has from its offer until both data channels are open.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);

/// How a NetherNet server is reached and what it says about itself.
pub struct NetherNetConfig {
    /// Where signaling listens over TCP. Port 0 takes a free one.
    pub signaling_address: SocketAddr,
    /// The UDP port every connection shares, on the same address. Port 0 takes a free one.
    pub webrtc_port: u16,
    /// Addresses to announce besides what this host holds, as IP literals or host names, either
    /// with a port. When empty, the address the client typed in is announced as well.
    pub advertised_addresses: Vec<String>,
    /// Finds the public address of this host with them. Only without advertised addresses and media
    /// relays.
    pub stun_servers: StunServers,
    /// Serves signaling over HTTPS, and refuses plain HTTP then.
    pub https: Option<Https>,
    /// Sent with every signaling response.
    pub response_headers: ResponseHeaders,
    /// The proxies whose X-Forwarded-For says where a client signals from.
    pub forwarded_for_proxies: IpRangeSet,
    /// The proxies whose PROXY protocol header does, if they send one.
    pub proxy_protocol_proxies: IpRangeSet,
    /// The PROXY protocol relays in front of the UDP port. With any, nobody gets past them, and the
    /// advertised addresses have to be theirs.
    pub media_relays: IpRangeSet,
    /// Report the address a signaling proxy declared rather than where the traffic comes from.
    pub prefer_proxied_address: bool,
    pub identity: OperatorIdentity,
    /// Whose tokens may join.
    pub trust: Arc<dyn TokenTrust>,
    /// Answers a ping.
    pub status: Box<dyn Fn(SocketAddr) -> ServerStatus + Send + Sync>,
    /// Told about each client that got an answer and never got connected.
    pub on_join_failed: Box<dyn Fn(JoinFailure) + Send + Sync>,
    /// Whether the addresses of clients may be logged right now.
    pub log_addresses: Box<dyn Fn() -> bool + Send + Sync>,
}

/// The UDP port connections share. It is free again once this and the last connection are gone.
pub struct WebRtcPort {
    pub(in crate::network) mux: Arc<UdpMux>,
    dispatch: JoinHandle<()>,
}

impl WebRtcPort {
    /// Port 0 takes a free one. With any relays, nobody gets past them.
    pub fn bind(address: SocketAddr, relays: IpRangeSet) -> Result<Self, ConnectionError> {
        let mux = UdpMux::bind(address, relays).map_err(|error| cannot_bind("UDP", address, error))?;
        Ok(Self { dispatch: tokio::spawn(mux.clone().dispatch()), mux })
    }

    pub fn number(&self) -> u16 {
        self.mux.port()
    }
}

impl Drop for WebRtcPort {
    fn drop(&mut self) {
        self.dispatch.abort();
    }
}

/// Accepts Bedrock clients over NetherNet.
pub struct NetherNetListener {
    accepted: mpsc::Receiver<Connection>,
    signaling_address: SocketAddr,
    webrtc_port: u16,
    /// Until it is stopped.
    port: Option<Arc<WebRtcPort>>,
    advertised: Vec<SocketAddr>,
    discovered: Discovered,
    tasks: Vec<JoinHandle<()>>,
}

impl NetherNetListener {
    /// Binds both ports and starts answering.
    pub async fn bind(config: NetherNetConfig) -> Result<Self, ConnectionError> {
        let refused = |reason: String| Err(ConnectionError::InvalidAddress(reason));
        let relayed = !config.media_relays.is_empty();
        let mut advertised = resolve_advertised(&config.advertised_addresses).await?;
        if !config.stun_servers.is_empty() && relayed {
            return refused(
                "PROXY protocol relays front the media port, so STUN discovery would announce an address players cannot \
                 reach"
                    .to_owned(),
            );
        }
        if !config.stun_servers.is_empty() && !advertised.is_empty() {
            return refused("STUN discovery and advertised addresses cannot both be set".to_owned());
        }
        if relayed && advertised.is_empty() {
            warn!(
                "PROXY protocol relays front the media port, but no advertised addresses name them, so answers carry \
                 this host's own addresses. Players can only connect if something in front of signaling rewrites the \
                 answers to name the relays."
            );
        }
        let bound = config.signaling_address.ip();
        if advertised.is_empty() && config.stun_servers.is_empty() && !relayed && !bound.is_unspecified() {
            advertised.push(SocketAddr::new(bound, 0));
        }

        let http = signaling::listen(config.signaling_address)
            .map_err(|error| cannot_bind("TCP", config.signaling_address, error))?;
        let http = TcpListener::from_std(http.into())?;
        let signaling_address = http.local_addr()?;
        let media = SocketAddr::new(bound, config.webrtc_port);
        let port = WebRtcPort::bind(media, config.media_relays)?;
        let mux = port.mux.clone();
        let webrtc_port = mux.port();
        if let Some(own) = advertised.iter().find(|endpoint| relayed && mux.is_at(**endpoint)) {
            return refused(format!(
                "{own} is this host's own media endpoint, which players only reach through the PROXY protocol relays"
            ));
        }

        // As clients get them, where port 0 stands for the media port
        let mut announced = advertised.clone();
        for address in announced.iter_mut().filter(|address| address.port() == 0) {
            address.set_port(webrtc_port);
        }

        let (accepted_sender, accepted) = mpsc::channel(ACCEPT_QUEUE);
        let discovered = Discovered::default();
        let mut tasks = Vec::new();
        if !config.stun_servers.is_empty() {
            tasks.push(tokio::spawn(stun::discover(mux.clone(), config.stun_servers.0, discovered.clone())));
        }
        let answerer = Answerer {
            mux,
            advertised,
            discovered: discovered.clone(),
            prefer_proxied: config.prefer_proxied_address,
            identity: config.identity,
            accepted: accepted_sender,
            on_join_failed: config.on_join_failed.into(),
        };
        let signaling = Arc::new(Signaling::new(
            answerer,
            signaling::Settings {
                trust: config.trust,
                status: config.status,
                https: config.https,
                response_headers: config.response_headers.0,
                forwarded_for_proxies: config.forwarded_for_proxies,
                proxy_protocol_proxies: config.proxy_protocol_proxies,
                log_addresses: config.log_addresses,
            },
        ));
        tasks.push(tokio::spawn(signaling.serve(http)));
        Ok(Self {
            accepted,
            signaling_address,
            webrtc_port,
            port: Some(Arc::new(port)),
            advertised: announced,
            discovered,
            tasks,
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

    /// The same port, for whoever else sends players to it. `None` once this is stopped.
    pub fn port(&self) -> Option<Arc<WebRtcPort>> {
        self.port.clone()
    }

    /// The configured addresses clients are told. Without any, they get the ones this host holds.
    pub fn advertised(&self) -> &[SocketAddr] {
        &self.advertised
    }

    /// The public addresses STUN servers currently report. Stays up to date after this returned.
    pub fn discovered(&self) -> Discovered {
        self.discovered.clone()
    }

    /// Stops answering clients and frees the ports once the last connection is gone.
    pub fn stop(&mut self) {
        self.accepted.close();
        self.port = None;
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
    pub(super) mux: Arc<UdpMux>,
    /// Port 0 stands for the media port.
    pub(super) advertised: Vec<SocketAddr>,
    pub(super) discovered: Discovered,
    pub(super) prefer_proxied: bool,
    pub(super) identity: OperatorIdentity,
    pub(super) accepted: mpsc::Sender<Connection>,
    pub(super) on_join_failed: Arc<dyn Fn(JoinFailure) + Send + Sync>,
}

impl Answerer {
    /// The answer to an offer. The connection waits for the client from then on.
    ///
    /// `typed` is the endpoint the client reached signaling at, if it is worth announcing.
    pub fn answer(
        &self,
        offer_sdp: &str,
        player: PlayerIdentity,
        client: SourcedAddress,
        typed: Option<SocketAddr>,
    ) -> Result<String, String> {
        let offer = Offer::parse(offer_sdp)?;
        let hosts = self.mux.hosts();
        let local = local_side(&hosts, self.mux.port());
        let credentials = IceCreds::new();

        let (hash_func, bytes) = offer.fingerprint;
        let parties = Parties {
            local: credentials.clone(),
            certificate: None,
            remote: IceCreds { ufrag: offer.ice_ufrag, pass: offer.ice_pwd },
            fingerprint: Fingerprint { hash_func, bytes },
            dtls_active: offer.dtls_active,
        };
        let mut link = answering(&local, parties)?;
        let fingerprint = link.rtc.direct_api().local_dtls_fingerprint().bytes.clone();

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
        // Behind relays this side only answers the checks a client sends through one
        let mut remote = if self.mux.is_relayed() { Vec::new() } else { offer.candidates };
        if !self.mux.is_relayed() && !sdp::has_routable_host_candidate(&gathered) {
            remote.extend(sdp::inferred_peer_candidates(offer_sdp, client.address.ip()));
        }
        for candidate in &remote {
            match Candidate::from_sdp_string(candidate) {
                Ok(candidate) => link.rtc.add_remote_candidate(candidate),
                Err(error) => debug!("Ignoring a candidate of the client: {error}"),
            }
        }
        let announced = if self.advertised.is_empty() {
            let mut added = self.discovered.endpoints();
            added.extend(typed);
            sdp::with_added_endpoints(&gathered, &added)
        } else if self.mux.is_relayed() {
            sdp::with_relayed_candidates(&gathered, &self.advertised)
        } else {
            sdp::with_advertised_candidates(&gathered, &self.advertised)
        };
        let answer = self.identity.with_assertion(&announced)?;

        let (route, datagrams) = self.mux.register(&credentials.ufrag);
        let joining = Joining {
            player: player.name,
            binding: TransportIdentityBinding::to_player(player.public_key),
            signaled: client,
            prefer_proxied: self.prefer_proxied,
            candidates: remote.iter().filter_map(|candidate| sdp::endpoint_of(candidate)).collect(),
            turn_relays: offer.relays,
            handshake_timeout: HANDSHAKE_TIMEOUT,
            ticket: None,
        };
        let peer = Peer::new(link, route, datagrams, local, joining, self.accepted.clone());
        let port = self.mux.port();
        let on_join_failed = self.on_join_failed.clone();
        tokio::spawn(async move {
            if let Some(failure) = peer.run(port).await {
                on_join_failed(failure);
            }
        });
        Ok(answer)
    }

    /// The endpoint a client that signaled directly typed in, from its Host header, which is what an
    /// operator would otherwise advertise. Only an IP literal a peer could reach.
    ///
    /// When signaling and media share a port number, one forward carries both, so the typed port is
    /// the outside one for media too. Otherwise it is signaling's alone.
    pub fn typed_endpoint(&self, host: &str, signaling_port: u16) -> Option<SocketAddr> {
        let typed = super::endpoint::parse_endpoint(host)?;
        if !self.advertised.is_empty() || self.mux.is_relayed() || !super::endpoint::advertisable(typed.ip()) {
            return None;
        }
        let media = self.mux.port();
        let port = if signaling_port == media && typed.port() != 0 { typed.port() } else { media };
        Some(SocketAddr::new(typed.ip(), port))
    }
}
