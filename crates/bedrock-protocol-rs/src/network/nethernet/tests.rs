//! Joins over HTTP and UDP on localhost, with a client of our own.
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/RelayedJoinTest.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/test/java/org/cloudburstmc/netty/channel/nethernet/RelayedJoinTest.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/RemoteAddressTest.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/test/java/org/cloudburstmc/netty/channel/nethernet/RemoteAddressTest.java
//!
//! Ported from: org/cloudburstmc/netty/channel/nethernet/signaling/StunDiscoveryJoinTest.java
//! Link: https://github.com/CloudburstMC/Network/blob/develop/transport-nethernet/src/test/java/org/cloudburstmc/netty/channel/nethernet/signaling/StunDiscoveryJoinTest.java

#![expect(clippy::disallowed_methods, reason = "it is a test")]

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bytes::Bytes;
use futures::future::join_all;
use p384::ecdsa::SigningKey;
use p384::elliptic_curve::Generate;
use rak_rs::Throttle;
use str0m::channel::{ChannelConfig, ChannelId, Reliability};
use str0m::config::Fingerprint;
use str0m::ice::IceCreds;
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, Input, Output, Rtc};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::mpsc;
use tokio::time::timeout;

use super::identity::tests::{claims_of, player_offer};
use super::names::LongNames;
use super::sdp::{endpoint_of, Offer};
use super::{
    AddressSource, AnyToken, NetherNetConfig, NetherNetListener, OperatorIdentity, ResponseHeaders, ServerStatus,
    StunServers, RELIABLE_CHANNEL_LABEL, UNRELIABLE_CHANNEL_LABEL,
};
use crate::network::testing::slow_path;
use crate::network::{Connection, DisconnectReason, IpRangeSet};

pub(in crate::network) const SOON: Duration = Duration::from_secs(10);

/// A server on free ports of localhost.
pub(super) fn config() -> NetherNetConfig {
    NetherNetConfig {
        signaling_address: "127.0.0.1:0".parse().unwrap(),
        webrtc_address: "127.0.0.1:0".parse().unwrap(),
        advertised_addresses: Vec::new(),
        stun_servers: StunServers::default(),
        https: None,
        response_headers: ResponseHeaders::default(),
        forwarded_for_proxies: IpRangeSet::default(),
        proxy_protocol_proxies: IpRangeSet::default(),
        media_relays: IpRangeSet::default(),
        prefer_proxied_address: false,
        throttle: None,
        on_join_throttled: Box::new(|_| {}),
        identity: OperatorIdentity::generate("Test"),
        trust: Arc::new(AnyToken),
        status: Box::new(|_| ServerStatus {
            motd: "Hello".to_owned(),
            sub_motd: "There".to_owned(),
            protocol: 1,
            version: "1".to_owned(),
            players: 0,
            max_players: 1,
            self_signed_auth: true,
        }),
        on_join_failed: Box::new(|_| {}),
        log_addresses: Box::new(|| false),
    }
}

pub(super) async fn localhost() -> IpRangeSet {
    IpRangeSet::parse(&["127.0.0.0/8"]).await
}

/// The status line with the headers, and the body of one response. Leaves the connection open.
pub(super) async fn exchange(stream: &mut (impl AsyncRead + AsyncWrite + Unpin), request: &str) -> (String, String) {
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut read = Vec::new();
    let head = loop {
        if let Some(end) = read.windows(4).position(|window| window == b"\r\n\r\n") {
            break end + 4;
        }
        assert_ne!(stream.read_buf(&mut read).await.unwrap(), 0, "closed without a response");
    };
    let headers = String::from_utf8(read[..head].to_vec()).unwrap();
    let length: usize = headers
        .lines()
        .find_map(|line| line.strip_prefix("content-length: "))
        .expect("every response has a length")
        .parse()
        .unwrap();
    while read.len() < head + length {
        assert_ne!(stream.read_buf(&mut read).await.unwrap(), 0, "closed within a body");
    }
    assert_eq!(read.len(), head + length);
    (headers, String::from_utf8(read[head..].to_vec()).unwrap())
}

pub(super) fn post(path: &str, headers: &str, body: &str) -> String {
    format!("POST {path} HTTP/1.1\r\n{headers}Content-Length: {}\r\n\r\n{body}", body.len())
}

/// Version 2 of the PROXY protocol header, for `protocol` (TCP is 1, UDP is 2) from a client to anywhere.
pub(super) fn proxy_header(client: &str, protocol: u8) -> Vec<u8> {
    let SocketAddr::V4(client) = client.parse().unwrap() else {
        panic!("only IPv4");
    };
    let mut header = b"\r\n\r\n\0\r\nQUIT\n\x21".to_vec();
    header.extend([0x10 | protocol, 0, 12]);
    header.extend(client.ip().octets());
    header.extend([127, 0, 0, 1]);
    header.extend(client.port().to_be_bytes());
    header.extend([0, 1]);
    header
}

/// What a client sends to open a connection, signed by a player.
pub(super) fn offer(rtc: &mut Rtc, candidate: &str) -> String {
    let key = SigningKey::generate();
    player_offer(&description(rtc, candidate), &key, claims_of(&key))
}

fn description(rtc: &mut Rtc, candidate: &str) -> String {
    let api = rtc.direct_api();
    let IceCreds { ufrag, pass } = api.local_ice_credentials();
    let digest: Vec<String> = api.local_dtls_fingerprint().bytes.iter().map(|byte| format!("{byte:02X}")).collect();
    format!(
        "v=0\r\no=rtc 1 0 IN IP4 127.0.0.1\r\ns=-\r\nt=0 0\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\n\
         c=IN IP4 0.0.0.0\r\na=mid:0\r\na=setup:actpass\r\na=sctp-port:5000\r\na=max-message-size:262144\r\na=ice-ufrag:{ufrag}\r\na=ice-pwd:{pass}\r\n\
         a=fingerprint:sha-256 {}\r\na={candidate}\r\n",
        digest.join(":")
    )
}

/// A Bedrock client that signaled nowhere yet.
pub(in crate::network) struct Dialer {
    rtc: Box<Rtc>,
    pub socket: UdpSocket,
    pub address: SocketAddr,
}

impl Dialer {
    pub async fn new(bind: &str) -> Self {
        let socket = UdpSocket::bind(bind).await.unwrap();
        let address = socket.local_addr().unwrap();
        let mut rtc = Rtc::builder().clear_codecs().build(Instant::now());
        rtc.add_local_candidate(Candidate::host(address, "udp").unwrap());
        Self { rtc: Box::new(rtc), socket, address }
    }

    fn candidate(&self, kind: &str) -> String {
        format!("candidate:1 1 UDP 2130706431 {} {} {kind}", self.address.ip(), self.address.port())
    }

    /// Its offer without a signature. `kind` is the end of its one candidate, such as `typ host`.
    pub fn offer(&mut self, kind: &str) -> String {
        let candidate = self.candidate(kind);
        description(&mut self.rtc, &candidate)
    }

    /// Connects the way an answer says.
    pub fn connect(self, answer: &str) -> Player {
        let Self { mut rtc, socket, address } = self;
        let theirs = Offer::parse(answer).unwrap();
        for candidate in answer.lines().filter_map(|line| line.strip_prefix("a=")) {
            if endpoint_of(candidate).is_some() {
                rtc.add_remote_candidate(Candidate::from_sdp_string(candidate).unwrap());
            }
        }
        let mut api = rtc.direct_api();
        let remote = IceCreds { ufrag: theirs.ice_ufrag, pass: theirs.ice_pwd };
        let (local, remote, names) = LongNames::shorten(api.local_ice_credentials(), remote);
        api.set_local_ice_credentials(local);
        api.set_ice_controlling(true);
        api.set_remote_ice_credentials(remote);
        let (hash_func, bytes) = theirs.fingerprint;
        api.set_remote_fingerprint(Fingerprint { hash_func, bytes });
        api.start_dtls(theirs.dtls_active).unwrap();
        api.start_sctp(true);
        let reliable =
            api.create_data_channel(ChannelConfig { label: RELIABLE_CHANNEL_LABEL.to_owned(), ..Default::default() });
        api.create_data_channel(ChannelConfig {
            label: UNRELIABLE_CHANNEL_LABEL.to_owned(),
            ordered: false,
            reliability: Reliability::MaxRetransmits { retransmits: 0 },
            ..Default::default()
        });

        let (messages, received) = mpsc::unbounded_channel();
        let (sender, to_send) = mpsc::unbounded_channel();
        tokio::spawn(play(rtc, names, socket, reliable, messages, to_send));
        Player { address, answer: answer.to_owned(), received, sender }
    }
}

/// A Bedrock client, as far as the transport can tell.
pub(in crate::network) struct Player {
    pub address: SocketAddr,
    answer: String,
    /// The messages on the reliable channel, with their countdown byte.
    pub received: mpsc::UnboundedReceiver<Vec<u8>>,
    /// Goes out on the reliable channel. Dropping it leaves the game.
    pub sender: mpsc::UnboundedSender<Vec<u8>>,
}

impl Player {
    /// Signals with these headers, ahead of which a proxy may put something, and then connects.
    /// `kind` is the end of its one candidate, such as `typ host`.
    async fn join(server: &NetherNetListener, proxied: &[u8], headers: &str, kind: &str) -> Self {
        Self::signal(server, Dialer::new("127.0.0.1:0").await, proxied, headers, kind).await
    }

    async fn signal(server: &NetherNetListener, mut dialer: Dialer, proxied: &[u8], headers: &str, kind: &str) -> Self {
        let answer = dialer.ask(server, proxied, headers, kind).await;
        dialer.connect(&answer)
    }
}

impl Dialer {
    /// The answer to its offer.
    async fn ask(&mut self, server: &NetherNetListener, proxied: &[u8], headers: &str, kind: &str) -> String {
        let (status, answer) = self.try_to_ask(server, proxied, headers, kind).await;
        assert!(status.starts_with("HTTP/1.1 200 "), "{status}");
        answer
    }

    /// The headers and the body of the response to its offer.
    async fn try_to_ask(
        &mut self,
        server: &NetherNetListener,
        proxied: &[u8],
        headers: &str,
        kind: &str,
    ) -> (String, String) {
        let candidate = self.candidate(kind);
        let offer = offer(&mut self.rtc, &candidate);
        let mut signaling = TcpStream::connect(server.signaling_address()).await.unwrap();
        signaling.write_all(proxied).await.unwrap();
        exchange(&mut signaling, &post("/v1/join/1", headers, &offer)).await
    }
}

async fn play(
    mut rtc: Box<Rtc>,
    names: Option<LongNames>,
    socket: UdpSocket,
    reliable: ChannelId,
    messages: mpsc::UnboundedSender<Vec<u8>>,
    mut to_send: mpsc::UnboundedReceiver<Vec<u8>>,
) {
    let address = socket.local_addr().unwrap();
    let mut buffer = [0; 2048];
    let mut open = false;
    let mut leaves = false;
    while rtc.is_alive() {
        let wake = match rtc.poll_output().unwrap() {
            Output::Timeout(wake) => wake,
            Output::Transmit(datagram) => {
                let translated = names.as_ref().and_then(|names| names.leaving(&datagram.contents));
                let contents = translated.as_deref().unwrap_or(&datagram.contents);
                let _ = socket.send_to(contents, datagram.destination).await;
                continue;
            }
            Output::Event(Event::ChannelData(data)) => {
                assert_eq!(data.id, reliable);
                let _ = messages.send(data.data);
                continue;
            }
            Output::Event(event) => {
                open |= matches!(event, Event::ChannelOpen(id, _) if id == reliable);
                continue;
            }
        };
        tokio::select! {
            received = socket.recv_from(&mut buffer) => {
                let (length, source) = received.unwrap();
                let stun = names.as_ref().filter(|_| buffer[0] < 4);
                let contents = stun.map_or(buffer[..length].to_vec(), |names| names.arriving(&buffer[..length]).unwrap());
                let received = Receive::new(Protocol::Udp, source, address, &contents).unwrap();
                rtc.handle_input(Input::Receive(Instant::now(), received)).unwrap();
            }
            message = to_send.recv(), if open && !leaves => match message {
                Some(message) => assert!(rtc.channel(reliable).unwrap().write(true, &message).unwrap()),
                None => {
                    leaves = true;
                    rtc.close().unwrap();
                }
            },
            () = tokio::time::sleep_until(wake.into()) => rtc.handle_input(Input::Timeout(Instant::now())).unwrap(),
        }
    }
}

async fn accept(server: &mut NetherNetListener) -> Connection {
    timeout(SOON, server.accept()).await.expect("the client connects").unwrap()
}

/// Waits for what the once-a-second statistics or another task bring about.
pub(in crate::network) async fn eventually(what: &str, mut check: impl FnMut() -> bool) {
    let started = Instant::now();
    while !check() {
        assert!(started.elapsed() < SOON, "{what}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_client_joins_talks_and_leaves() {
    let mut server = NetherNetListener::bind(config()).await.unwrap();
    let mut player = Player::join(&server, b"", "", "typ host").await;
    let connection = accept(&mut server).await;

    let (signaled, reported) = connection.nethernet_addresses().unwrap();
    assert_eq!((signaled.source, signaled.via), (AddressSource::Signaling, None));
    assert_eq!((reported.address, reported.source, reported.via), (player.address, AddressSource::Ice, None));
    assert_eq!(connection.address(), player.address);

    // One segment, so a countdown of zero, then the length of the only packet
    player.sender.send(b"\0\x05hello".to_vec()).unwrap();
    assert_eq!(timeout(SOON, connection.recv_raw()).await.unwrap().unwrap(), [Bytes::from_static(b"hello")]);
    connection.send_raw(Bytes::from_static(b"welcome")).await.unwrap();
    assert_eq!(timeout(SOON, player.received.recv()).await.unwrap().unwrap(), b"\0\x07welcome");

    // More than one segment, numbered down
    connection.send_raw(Bytes::from(vec![7; 25_000])).await.unwrap();
    for countdown in [2, 1, 0] {
        assert_eq!(timeout(SOON, player.received.recv()).await.unwrap().unwrap()[0], countdown);
    }

    eventually("statistics", || connection.nethernet_stats().is_some_and(|stats| stats.round_trip.is_some())).await;
    let stats = connection.nethernet_stats().unwrap();
    assert_eq!(stats.path, "host -> host");
    assert!(stats.round_trip.is_some_and(|time| time < Duration::from_secs(1)), "{stats:?}");
    assert!(stats.bytes_sent > 25_000 && stats.datagrams_sent > 20, "{stats:?}");
    assert!(
        stats.bytes_received > stats.datagrams_received && stats.unread == 0 && stats.queued_to_send == 0,
        "{stats:?}"
    );
    // What str0m doesn't show of its SCTP association
    let sctp = stats.sctp;
    assert!(sctp.rtt < sctp.rto && sctp.rto <= Duration::from_secs(60), "{sctp:?}");
    assert!(sctp.congestion_window > 1200 && sctp.peer_receive_window > 25_000, "{sctp:?}");
    assert_eq!((sctp.unacknowledged_chunks, sctp.receive_queue, sctp.timeouts), (0, 0, 0), "{sctp:?}");

    drop(player.sender);
    assert!(timeout(SOON, connection.recv_raw()).await.unwrap().is_err());
    assert_eq!(connection.disconnect_reason(), Some(DisconnectReason::ClosedByRemotePeer));
}

#[tokio::test]
async fn a_client_that_sends_more_than_is_read_has_to_wait() {
    const MESSAGES: usize = 1000;
    let mut server = NetherNetListener::bind(config()).await.unwrap();
    let key = SigningKey::generate();
    let client =
        super::client::connect(server.signaling_address(), &key, &serde_json::from_value(claims_of(&key)).unwrap())
            .await
            .unwrap();
    let connection = accept(&mut server).await;
    let send = || async {
        for _ in 0..MESSAGES {
            client.send_raw(vec![7; 9000].into()).await.unwrap();
        }
    };
    send().await;
    let unread = || connection.nethernet_stats().unwrap().unread;
    eventually("the queue is full", || unread() > super::MAX_UNREAD_BYTES).await;
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert!(unread() < super::MAX_UNREAD_BYTES + 200_000, "{}", unread());
    // Nothing is lost once somebody reads
    for _ in 0..MESSAGES {
        assert_eq!(timeout(SOON, connection.recv_raw()).await.unwrap().unwrap()[0].len(), 9000);
    }
    send().await;
    eventually("the connection is given up", || connection.disconnect_reason().is_some()).await;
    assert_eq!(connection.disconnect_reason(), Some(DisconnectReason::QueueTooLong));
}

/// A client who is this far away, in one direction.
async fn join_from_afar(server: &mut NetherNetListener, delay: Duration) -> (Player, Connection) {
    let port = server.webrtc_port();
    let path = slow_path(([127, 0, 0, 1], port).into(), delay).await;
    let mut dialer = Dialer::new("127.0.0.1:0").await;
    dialer.address = path; // so that nobody finds a shorter way
    let answer = dialer.ask(server, b"", "", "typ host").await;
    let answer = answer.replace(&format!(" {port} typ"), &format!(" {} typ", path.port()));
    let player = dialer.connect(&answer);
    (player, accept(server).await)
}

#[tokio::test]
async fn the_way_to_the_client_and_back_is_measured() {
    let mut server = NetherNetListener::bind(config()).await.unwrap();
    let (_player, connection) = join_from_afar(&mut server, Duration::from_millis(30)).await;
    eventually("the ping", || !connection.ping().is_zero()).await;
    assert!((60..1000).contains(&connection.ping().as_millis()), "{:?}", connection.ping());
}

#[tokio::test]
async fn a_declared_address_stands_only_when_told() {
    for prefer_proxied_address in [false, true] {
        let mut server = NetherNetListener::bind(NetherNetConfig {
            forwarded_for_proxies: localhost().await,
            prefer_proxied_address,
            ..config()
        })
        .await
        .unwrap();
        let player = Player::join(&server, b"", "X-Forwarded-For: 198.51.100.1\r\n", "typ host").await;
        let connection = accept(&mut server).await;
        let (signaled, reported) = connection.nethernet_addresses().unwrap();
        assert_eq!(signaled.source, AddressSource::SignalingForwardedFor);
        assert_eq!(signaled.address.ip().to_string(), "198.51.100.1");
        assert_eq!(signaled.via.unwrap().ip().to_string(), "127.0.0.1");
        if prefer_proxied_address {
            assert_eq!(reported, signaled);
        } else {
            assert_eq!((reported.address, reported.source), (player.address, AddressSource::Ice));
        }
    }
}

/// Ported from: `NetherNetServerOwnershipTest.refusedJoinCreatesNoPeerAndAnAcceptedOneIsReleasedOnClose`
#[tokio::test]
async fn an_address_has_only_so_many_connections() {
    let (told, mut throttled) = mpsc::unbounded_channel();
    let mut server = NetherNetListener::bind(NetherNetConfig {
        forwarded_for_proxies: localhost().await,
        on_join_throttled: Box::new(move |client| told.send(client.ip().to_string()).unwrap()),
        throttle: Some(Throttle { max_connections: 2, max_connects: 100, window: Duration::from_secs(60) }),
        ..config()
    })
    .await
    .unwrap();
    let from = |address: &str| format!("X-Forwarded-For: {address}\r\n");
    let first = Player::join(&server, b"", &from("198.51.100.1"), "typ host").await;
    let connection = accept(&mut server).await;
    let _second = Player::join(&server, b"", &from("198.51.100.1"), "typ host").await;
    let _stays = accept(&mut server).await;

    let refused = async || {
        let mut dialer = Dialer::new("127.0.0.1:0").await;
        dialer.try_to_ask(&server, b"", &from("198.51.100.1"), "typ host").await.0.starts_with("HTTP/1.1 500 ")
    };
    assert!(refused().await);
    assert_eq!(throttled.try_recv().unwrap(), "198.51.100.1");
    // Neither does that keep others out, nor those of whom the proxy says nothing
    for headers in [&from("198.51.100.2"), "", "", ""] {
        Dialer::new("127.0.0.1:0").await.ask(&server, b"", headers, "typ host").await;
    }
    assert!(throttled.try_recv().is_err());

    drop(first.sender);
    assert!(timeout(SOON, connection.recv_raw()).await.unwrap().is_err());
    let started = Instant::now();
    while refused().await {
        assert!(started.elapsed() < SOON, "the place stays taken");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // The offer that got in counts until its handshake is over
    assert!(refused().await);
}

#[tokio::test]
async fn a_client_may_have_the_longest_name_there_is() {
    let mut server = NetherNetListener::bind(config()).await.unwrap();
    let mut dialer = Dialer::new("127.0.0.1:0").await;
    let credentials = IceCreds { ufrag: "u".repeat(256), pass: "p".repeat(256) };
    dialer.rtc.direct_api().set_local_ice_credentials(credentials);
    let player = Player::signal(&server, dialer, b"", "", "typ host").await;
    let connection = accept(&mut server).await;
    connection.send_raw(Bytes::from_static(b"welcome")).await.unwrap();
    assert_eq!(connection.address(), player.address);
}

/// Puts a PROXY protocol header ahead of what clients send, each through a socket of its own, as HAProxy
/// and the like do for UDP.
struct Relay {
    address: SocketAddr,
    /// The sockets towards the server, by client.
    flows: Arc<Mutex<HashMap<SocketAddr, SocketAddr>>>,
    server: Arc<Mutex<Option<SocketAddr>>>,
    silent: Arc<AtomicBool>,
}

impl Relay {
    async fn start() -> Self {
        let front = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let relay = Self {
            address: front.local_addr().unwrap(),
            flows: Arc::default(),
            server: Arc::default(),
            silent: Arc::default(),
        };
        let (flows, server, silent) = (relay.flows.clone(), relay.server.clone(), relay.silent.clone());
        tokio::spawn(async move {
            let mut sockets: HashMap<SocketAddr, Arc<UdpSocket>> = HashMap::new();
            let mut buffer = [0; 2048];
            loop {
                let (length, client) = front.recv_from(&mut buffer).await.unwrap();
                if silent.load(Ordering::Relaxed) {
                    continue;
                }
                if let Entry::Vacant(socket) = sockets.entry(client) {
                    let flow = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
                    let server = server.lock().unwrap().unwrap();
                    flow.connect(server).await.unwrap();
                    flows.lock().unwrap().insert(client, flow.local_addr().unwrap());
                    socket.insert(flow.clone());
                    let (front, silent) = (front.clone(), silent.clone());
                    tokio::spawn(async move {
                        let mut buffer = [0; 2048];
                        while let Ok(length) = flow.recv(&mut buffer).await {
                            if !silent.load(Ordering::Relaxed) {
                                front.send_to(&buffer[..length], client).await.unwrap();
                            }
                        }
                    });
                }
                let mut datagram = proxy_header(&client.to_string(), 2);
                datagram.extend(&buffer[..length]);
                sockets[&client].send(&datagram).await.unwrap();
            }
        });
        relay
    }

    async fn server(&self) -> NetherNetListener {
        let server = NetherNetListener::bind(NetherNetConfig {
            advertised_addresses: vec![self.address.to_string()],
            media_relays: localhost().await,
            proxy_protocol_proxies: localhost().await,
            ..config()
        })
        .await
        .unwrap();
        *self.server.lock().unwrap() = Some(SocketAddr::new(server.signaling_address().ip(), server.webrtc_port()));
        server
    }

    fn flow(&self, client: SocketAddr) -> SocketAddr {
        self.flows.lock().unwrap()[&client]
    }
}

#[tokio::test]
async fn joins_through_a_relay_under_its_own_address() {
    let relay = Relay::start().await;
    let mut server = relay.server().await;
    let player = Player::join(&server, &proxy_header("198.51.100.1:19132", 1), "", "typ host").await;
    let connection = accept(&mut server).await;
    assert!(!player.answer.contains(&format!(" {} typ", server.webrtc_port())), "{}", player.answer);

    let (signaled, reported) = connection.nethernet_addresses().unwrap();
    assert_eq!(
        (signaled.address.to_string(), signaled.source),
        ("198.51.100.1:19132".to_owned(), AddressSource::SignalingProxyProtocol)
    );
    assert_eq!((reported.address, reported.source), (player.address, AddressSource::IceProxyProtocol));
    assert_eq!(reported.via, Some(relay.flow(player.address)));
}

#[tokio::test]
async fn a_client_behind_turn_keeps_the_signaled_address() {
    let relay = Relay::start().await;
    let mut server = relay.server().await;
    let kind = "typ relay raddr 0.0.0.0 rport 0";
    let player = Player::join(&server, &proxy_header("198.51.100.1:19132", 1), "", kind).await;
    let connection = accept(&mut server).await;
    let (signaled, reported) = connection.nethernet_addresses().unwrap();
    assert_eq!(reported, signaled);
    assert_eq!(connection.address().to_string(), "198.51.100.1:19132");
    assert_eq!(connection.nethernet_stats().unwrap().path, "host -> prflx");
    drop(player);
}

#[tokio::test]
#[ignore = "takes the half minute a connection gets to come back"]
async fn a_client_that_went_silent_is_gone_after_a_while() {
    let relay = Relay::start().await;
    let mut server = relay.server().await;
    let players = [Player::join(&server, b"", "", "typ host").await, Player::join(&server, b"", "", "typ host").await];
    let connections = [accept(&mut server).await, accept(&mut server).await];
    // Until all that opening a connection takes is acknowledged
    let quiet = |connection: &Connection| connection.nethernet_stats().is_some_and(|stats| stats.round_trip.is_some());
    eventually("a second of peace", || connections.iter().all(quiet)).await;
    relay.silent.store(true, Ordering::Relaxed);
    let silent = Instant::now();
    connections[0].send_raw(Bytes::from_static(b"anyone?")).await.unwrap();
    for (connection, reason) in connections.iter().zip([DisconnectReason::TimedOut, DisconnectReason::ConnectionLost]) {
        assert!(timeout(Duration::from_secs(40), connection.recv_raw()).await.unwrap().is_err());
        assert_eq!(connection.disconnect_reason(), Some(reason));
    }
    assert!((15..35).contains(&silent.elapsed().as_secs()), "{:?}", silent.elapsed());
    drop(players);
}

/// A STUN server that sees everyone at one address.
pub(in crate::network) async fn stun_server(mapped: SocketAddr) -> SocketAddr {
    let stun = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let address = stun.local_addr().unwrap();
    tokio::spawn(async move {
        let mut buffer = [0; 512];
        loop {
            let (_, from) = stun.recv_from(&mut buffer).await.unwrap();
            let transaction = buffer[8..20].try_into().unwrap();
            stun.send_to(&super::stun::message::response(&transaction, mapped), from).await.unwrap();
        }
    });
    address
}

#[tokio::test]
async fn answers_carry_what_a_stun_server_sees() {
    let stun = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let mapped: SocketAddr = "11.22.33.44:40404".parse().unwrap();
    let mut server = NetherNetListener::bind(NetherNetConfig {
        stun_servers: StunServers::parse(&[format!("stun:{}", stun.local_addr().unwrap())]).unwrap(),
        ..config()
    })
    .await
    .unwrap();
    let port = server.webrtc_port();
    assert!(server.discovered().endpoints().is_empty());
    tokio::spawn(async move {
        let mut buffer = [0; 512];
        loop {
            let (_, from) = stun.recv_from(&mut buffer).await.unwrap();
            assert_eq!(from.port(), port, "asked from the port players use");
            let transaction = buffer[8..20].try_into().unwrap();
            stun.send_to(&super::stun::message::response(&transaction, mapped), from).await.unwrap();
        }
    });

    let discovered = server.discovered();
    eventually("a mapping", || !discovered.endpoints().is_empty()).await;
    assert_eq!(discovered.endpoints(), [mapped, SocketAddr::new(mapped.ip(), port)]);
    assert!(server.advertised().is_empty());
    let player = Player::join(&server, b"", "", "typ host").await;
    for announced in [
        format!(" 127.0.0.1 {port} typ host\r\n"),
        format!(" 11.22.33.44 40404 typ srflx raddr 127.0.0.1 rport {port}\r\n"),
        format!(" 11.22.33.44 {port} typ srflx raddr 127.0.0.1 rport {port}\r\n"),
    ] {
        assert!(player.answer.contains(&announced), "{announced} in {}", player.answer);
    }
    accept(&mut server).await;
}

#[tokio::test]
async fn refuses_settings_that_leave_players_outside() {
    let bind = |config: NetherNetConfig| async { NetherNetListener::bind(config).await.err().unwrap().to_string() };
    let stun_servers = || StunServers::parse(&["stun:127.0.0.1:3478".to_owned()]).unwrap();

    let refused =
        bind(NetherNetConfig { stun_servers: stun_servers(), media_relays: localhost().await, ..config() }).await;
    assert!(refused.contains("STUN"), "{refused}");
    let advertised_addresses = vec!["1.1.1.1".to_owned()];
    let refused = bind(NetherNetConfig { stun_servers: stun_servers(), advertised_addresses, ..config() }).await;
    assert!(refused.contains("STUN"), "{refused}");
    let advertised_addresses = vec!["nothing.invalid".to_owned()];
    let refused = bind(NetherNetConfig { advertised_addresses, ..config() }).await;
    assert!(refused.contains("Could not resolve advertised address nothing.invalid"), "{refused}");

    // The relay it names is this very server
    let port = UdpSocket::bind("127.0.0.1:0").await.unwrap().local_addr().unwrap().port();
    let refused = bind(NetherNetConfig {
        webrtc_address: SocketAddr::from(([127, 0, 0, 1], port)),
        advertised_addresses: vec![format!("127.0.0.1:{port}")],
        media_relays: localhost().await,
        ..config()
    })
    .await;
    assert!(refused.contains("own media endpoint"), "{refused}");
}

/// These run where every player's datagrams arrive, so a panic would end the game of all of them
#[test]
fn no_datagram_or_offer_panics() {
    use rand::{rngs::StdRng, Rng, SeedableRng};
    use str0m::ice::StunMessage;
    use str0m::IceCreds;

    let creds = |ufrag: usize| IceCreds { ufrag: "a".repeat(ufrag), pass: "password".to_owned() };
    let (_, _, names) = LongNames::shorten(creds(200), creds(20));
    let names = names.unwrap();
    let offer = "v=0\r\nm=application 9 UDP/DTLS/SCTP webrtc-datachannel\r\na=ice-ufrag:abcd\r\na=ice-pwd:secret\r\n\
                 a=fingerprint:sha-256 AB:CD\r\na=setup:actpass\r\na=candidate:1 1 UDP 5 192.0.2.1 5000 typ relay\r\n";
    let mut random = StdRng::seed_from_u64(1);
    for round in 0..200_000 {
        // A binding request or its answer, with attributes whose lengths can be wrong
        let mut message =
            vec![random.gen_range(0..2), if random.gen() { 1 } else { random.gen() }, 0, 0, 0x21, 0x12, 0xA4, 0x42];
        message.extend(random.gen::<[u8; 12]>());
        for _ in 0..random.gen_range(0..5) {
            let kinds =
                [0x0001, 0x0006, 0x0008, 0x0009, 0x0020, 0x0024, 0x0025, 0x8028, 0x8029, 0x802A, random.gen::<u16>()];
            let kind = kinds[random.gen_range(0..kinds.len())];
            let length = random.gen_range(0..32u16);
            message.extend(kind.to_be_bytes());
            message.extend(if random.gen_ratio(1, 10) { random.gen::<u16>() } else { length }.to_be_bytes());
            message.extend((0..length.next_multiple_of(4)).map(|_| random.gen::<u8>()));
        }
        let length = (message.len() - 20) as u16;
        message[2..4].copy_from_slice(&length.to_be_bytes());
        message.truncate(if random.gen_ratio(1, 10) { random.gen_range(0..=message.len()) } else { message.len() });
        if let Ok(parsed) = StunMessage::parse(&message) {
            parsed.is_binding_request();
            parsed.split_username();
        }
        names.arriving(&message);
        names.leaving(&message);
        super::stun::message::answered(&message);
        super::stun::message::mapped(&message);

        if round % 10 == 0 {
            let mut broken = offer.as_bytes().to_vec();
            for _ in 0..random.gen_range(1..5) {
                let index = random.gen_range(0..broken.len());
                broken[index] = random.gen_range(b' '..=b'~');
            }
            let broken = String::from_utf8(broken).unwrap();
            if let Ok(offer) = Offer::parse(&broken) {
                offer.candidates.iter().for_each(|candidate| _ = Candidate::from_sdp_string(candidate));
            }
            let from = "192.0.2.1".parse().unwrap();
            super::sdp::inferred_peer_candidates(&broken, from);
            super::sdp::with_added_endpoints(&broken, &["192.0.2.2:1".parse().unwrap()]);
            super::sdp::has_routable_host_candidate(&broken);
        }
    }
}

/// The transport gets what waits bit by bit, and closing is no reason to lose the rest of it.
#[tokio::test]
async fn everything_sent_before_closing_arrives_in_order() {
    let mut server = NetherNetListener::bind(config()).await.unwrap();
    let mut player = Player::join(&server, b"", "", "typ host").await;
    let connection = accept(&mut server).await;
    let batches: Vec<Bytes> = (0..60u8).map(|index| vec![index; usize::from(index) * 1500 + 1].into()).collect();
    for batch in &batches {
        connection.send_raw(batch.clone()).await.unwrap();
    }
    assert!(connection.nethernet_stats().unwrap().queued_to_send > 0);
    connection.close().await;

    for batch in &batches {
        let mut message = Vec::new();
        loop {
            let segment = timeout(SOON, player.received.recv()).await.unwrap().expect("everything arrives");
            message.extend_from_slice(&segment[1..]);
            if segment[0] == 0 {
                break;
            }
        }
        // The length of the packet is in front of it
        assert!(message.ends_with(batch) && message.len() <= batch.len() + 3);
    }
}

/// The limit for these is the one of RakNet, too
#[tokio::test]
async fn a_message_that_is_not_complete_counts() {
    const SEGMENT: usize = 10_000;
    /// What other tests may have at the same time
    const OTHERS: usize = 100_000;
    async fn send_all_but_the_last(player: &Player) {
        for following in (1..40).rev() {
            player.sender.send([vec![following], vec![7; SEGMENT]].concat()).unwrap();
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        eventually("it counts", || rak_rs::unfinished_bytes() >= 39 * SEGMENT).await;
    }
    let mut server = NetherNetListener::bind(config()).await.unwrap();
    let player = Player::join(&server, b"", "", "typ host").await;
    let connection = accept(&mut server).await;
    send_all_but_the_last(&player).await;
    player.sender.send([vec![0], vec![7; SEGMENT]].concat()).unwrap();
    eventually("it is complete", || rak_rs::unfinished_bytes() < OTHERS && connection.unread_bytes() > 40 * SEGMENT)
        .await;
    // It also ends with the connection
    send_all_but_the_last(&player).await;
    drop(player.sender);
    eventually("nothing is left", || rak_rs::unfinished_bytes() < OTHERS).await;
}

#[tokio::test]
async fn what_waits_for_a_slow_client_is_limited() {
    let mut server = NetherNetListener::bind(config()).await.unwrap();
    let (_player, connection) = join_from_afar(&mut server, Duration::from_millis(100)).await;
    let batch = Bytes::from(vec![7; 1024 * 1024]);
    let mut sent = 0;
    while connection.send_raw(batch.clone()).await.is_ok() {
        sent += 1;
        assert!(sent < 50, "it takes any number of batches");
        // So that they get from the first queue into the one of the peer
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    assert!((14..=20).contains(&sent), "{sent}");
    assert_eq!(connection.disconnect_reason(), Some(DisconnectReason::QueueTooLong));
}

/// As the session of a player does, which only gives the transport more when little waits there
async fn send_a_world(connection: &Connection, waits: impl Fn(&Connection) -> usize) {
    for index in 0..289 {
        while waits(connection) > 128 * 1024 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        connection.send_raw(vec![index as u8; 14_500].into()).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_on_its_way_does_not_wait_anymore() {
    let mut server = NetherNetListener::bind(config()).await.unwrap();
    let (_player, connection) = join_from_afar(&mut server, Duration::from_millis(200)).await;
    connection.send_raw(vec![7; 20_000].into()).await.unwrap();
    let held = || connection.nethernet_stats().unwrap().queued_to_send;
    assert!(held() >= 20_000);
    eventually("it is on its way", || connection.unsent_bytes() == 0).await;
    assert!(held() >= 20_000, "the client can't have it yet");
    eventually("the client has it", || held() == 0).await;
    // Much more than can be on its way
    for _ in 0..50 {
        connection.send_raw(vec![7; 20_000].into()).await.unwrap();
    }
    assert!(connection.unsent_bytes() > 500_000 && held() >= connection.unsent_bytes());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_sent_after_a_quiet_moment_is_not_lost_at_once() {
    const MESSAGES: u64 = 8;
    let players = (0..4).map(|_| async {
        let mut server = NetherNetListener::bind(config()).await.unwrap();
        let (_player, connection) = join_from_afar(&mut server, Duration::from_millis(50)).await;
        // As often as the statistics are updated
        tokio::time::sleep(Duration::from_secs(2)).await;
        let before = connection.nethernet_stats().unwrap().bytes_sent;
        for _ in 0..MESSAGES {
            connection.send_raw(vec![7; 1000].into()).await.unwrap();
            tokio::time::sleep(Duration::from_millis(850)).await;
        }
        tokio::time::sleep(Duration::from_millis(1200)).await;
        connection.nethernet_stats().unwrap().bytes_sent - before
    });
    let sent: u64 = join_all(players).await.into_iter().sum();
    // A few can really be late on a busy machine
    let once = 4 * MESSAGES * 1000;
    assert!(sent >= once && sent < once * 3 / 2, "{sent} bytes for {once}");
}

/// `cargo test -p bedrock-protocol-rs --release a_world_from_afar -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures, and takes a while"]
async fn a_world_from_afar() {
    let held: fn(&Connection) -> usize = |connection| connection.nethernet_stats().unwrap().queued_to_send;
    for delay in [25, 50, 75] {
        for (what, waits) in [("all", held), ("unsent", Connection::unsent_bytes)] {
            let mut times = Vec::new();
            for _ in 0..3 {
                let mut server = NetherNetListener::bind(config()).await.unwrap();
                let (mut player, connection) = join_from_afar(&mut server, Duration::from_millis(delay)).await;
                tokio::time::sleep(Duration::from_secs(2)).await;
                let started = Instant::now();
                let receive = async {
                    let mut left = 289;
                    while left > 0 {
                        left -= usize::from(player.received.recv().await.unwrap()[0] == 0);
                    }
                };
                tokio::join!(send_a_world(&connection, waits), receive);
                times.push(started.elapsed().as_secs_f32());
            }
            println!("{} ms there and back, waits for {what}: {times:.2?} s", delay * 2);
        }
    }
}

/// How long the chunks of a join take. `cargo test -p bedrock-protocol-rs --release join_takes -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore = "measures, and takes a while"]
async fn a_join_takes_this_long() {
    for delay in [0, 10, 25, 50, 100] {
        let mut server = NetherNetListener::bind(config()).await.unwrap();
        let (mut player, connection) = join_from_afar(&mut server, Duration::from_millis(delay)).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        let started = Instant::now();
        for _ in 0..289 {
            connection.send_raw(vec![7; 14_500].into()).await.unwrap();
        }
        let mut left = 289;
        while left > 0 {
            left -= usize::from(player.received.recv().await.unwrap()[0] == 0);
        }
        println!("{} ms there and back: {:?}", delay * 2, started.elapsed());
    }
}
