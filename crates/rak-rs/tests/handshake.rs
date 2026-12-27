//! What a server answers to single datagrams, over real UDP sockets on localhost.
//!
//! Ported from: org/cloudburstmc/netty/RakCookieTests.java, RakProxyTests.java
//! Link: https://github.com/CloudburstMC/Network/tree/develop/transport-raknet/src/test/java/org/cloudburstmc/netty

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rak_rs::protocol::{id, MAGIC, MAXIMUM_MTU, MINIMUM_MTU};
use rak_rs::{Client, CookieMode, Cookies, DisconnectReason, Listener, ListenerConfig, Reliability, ServerHandler};
use tokio::net::UdpSocket;
use tokio::time::timeout;

const SECRET: [u8; 32] = [7; 32];
const GUID: u64 = 0x0102_0304_0506_0708;
const CLIENT_GUID: u64 = 12345;
const SOON: Duration = Duration::from_secs(5);
const QUIET: Duration = Duration::from_millis(200);

/// Refuses one IP address, and remembers who asked.
#[derive(Clone, Default)]
struct Handler {
    banned: Option<IpAddr>,
    /// Who is no proxy
    no_proxy: Option<IpAddr>,
    asked: Arc<Mutex<Vec<(SocketAddr, SocketAddr)>>>,
}

impl ServerHandler for Handler {
    fn ping(&self, guid: u64, client: SocketAddr) -> String {
        format!("MCPE;{guid};{};§a", client.ip())
    }

    fn is_proxy(&self, sender: IpAddr) -> bool {
        self.no_proxy != Some(sender)
    }

    fn accepts(&self, sender: SocketAddr, client: SocketAddr) -> bool {
        self.asked.lock().unwrap().push((sender, client));
        self.banned != Some(client.ip())
    }
}

/// A client that speaks datagram by datagram.
struct Raw {
    listener: Listener,
    socket: UdpSocket,
}

impl Raw {
    async fn new(config: ListenerConfig, handler: Handler) -> Self {
        let config = ListenerConfig { guid: GUID, cookie_secret: SECRET, ..config };
        let listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config, handler).await.unwrap();
        let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        socket.connect(listener.address()).await.unwrap();
        Self { listener, socket }
    }

    async fn with_cookies(cookie_mode: CookieMode) -> Self {
        Self::new(ListenerConfig { cookie_mode, ..Default::default() }, Handler::default()).await
    }

    async fn send(&self, datagram: Vec<u8>) {
        self.socket.send(&datagram).await.unwrap();
    }

    async fn receive(&self) -> Vec<u8> {
        let mut buffer = [0; 2048];
        let length = timeout(SOON, self.socket.recv(&mut buffer)).await.expect("an answer").unwrap();
        buffer[..length].to_vec()
    }

    /// The next offline message, past those of a session.
    async fn receive_offline(&self) -> Vec<u8> {
        loop {
            let datagram = self.receive().await;
            if datagram[0] & 0x80 == 0 {
                return datagram;
            }
        }
    }

    async fn assert_silent(&self) {
        let mut buffer = [0; 2048];
        let answer = timeout(QUIET, self.socket.recv(&mut buffer)).await;
        assert!(answer.is_err(), "answered with {:?}", &buffer[..answer.unwrap().unwrap()]);
    }

    fn address(&self) -> SocketAddr {
        self.socket.local_addr().unwrap()
    }

    fn cookie(&self) -> u32 {
        Cookies::new(SECRET).generate(self.address(), 11, unix_time())
    }

    /// Opens a session without cookies.
    async fn open(&self, mtu: u16) {
        self.send(second_request(None, mtu)).await;
        assert_eq!(self.receive_offline().await[0], id::OPEN_CONNECTION_REPLY_2);
    }
}

fn unix_time() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

fn first_request(version: u8, padding: usize) -> Vec<u8> {
    [&[id::OPEN_CONNECTION_REQUEST_1], &MAGIC[..], &[version], &vec![0; padding]].concat()
}

fn second_request(cookie: Option<u32>, mtu: u16) -> Vec<u8> {
    let mut request = [&[id::OPEN_CONNECTION_REQUEST_2], &MAGIC[..]].concat();
    if let Some(cookie) = cookie {
        request.extend(cookie.to_be_bytes());
        request.push(0); // Challenge
    }
    request.extend([4, !127, !0, !0, !1, 0x4a, 0xbc]);
    request.extend(mtu.to_be_bytes());
    request.extend(CLIENT_GUID.to_be_bytes());
    request
}

/// One reliable message in a datagram.
fn datagram(index: u8, message: &[u8]) -> Vec<u8> {
    let bits = (message.len() as u16 * 8).to_be_bytes();
    [&[0x84, index, 0, 0, 0x40][..], &bits, &[index, 0, 0], message].concat()
}

fn connection_request(guid: u64, security: u8) -> Vec<u8> {
    [&[id::CONNECTION_REQUEST][..], &guid.to_be_bytes(), &[0, 0, 0, 0, 0, 0, 0, 9], &[security]].concat()
}

fn refusal(packet: u8) -> Vec<u8> {
    [&[packet], &MAGIC[..], &GUID.to_be_bytes()].concat()
}

#[tokio::test]
async fn answers_pings() {
    let raw = Raw::with_cookies(CookieMode::Active).await;
    raw.send([&[id::UNCONNECTED_PING, 1, 2, 3, 4, 5, 6, 7, 8], &MAGIC[..], &[0; 8]].concat()).await;
    let status = format!("MCPE;{GUID};127.0.0.1;§a");
    let expected = [
        &[id::UNCONNECTED_PONG, 1, 2, 3, 4, 5, 6, 7, 8],
        &GUID.to_be_bytes()[..],
        &MAGIC,
        &(status.len() as u16).to_be_bytes(),
        status.as_bytes(),
    ];
    assert_eq!(raw.receive().await, expected.concat());

    raw.send(vec![id::UNCONNECTED_PING; 33]).await; // Without the magic
    raw.send(vec![]).await;
    raw.assert_silent().await;
}

#[tokio::test]
async fn agrees_on_no_mtu_whose_datagrams_are_ignored() {
    let config = ListenerConfig { max_mtu: 9000, ..Default::default() };
    let raw = Raw::new(config, Handler::default()).await;
    raw.send(first_request(11, 2030)).await;
    let reply = raw.receive().await;
    assert_eq!(reply[0], id::OPEN_CONNECTION_REPLY_1);
    assert_eq!(u16::from_be_bytes(*reply.last_chunk().unwrap()), 2048);
}

#[tokio::test]
async fn ignores_what_is_larger_than_any_mtu() {
    let raw = Raw::with_cookies(CookieMode::Active).await;
    let ping = |size: usize| {
        let mut ping = [&[id::UNCONNECTED_PING, 1, 2, 3, 4, 5, 6, 7, 8], &MAGIC[..], &[0; 8]].concat();
        ping.resize(size, 0);
        ping
    };
    raw.send(ping(2048)).await;
    raw.receive().await;
    raw.send(ping(2049)).await;
    // macOS sends no more than 9216 bytes
    raw.send(ping(if cfg!(target_os = "macos") { 9000 } else { 60_000 })).await;
    raw.assert_silent().await;
}

#[tokio::test]
async fn the_first_reply_sends_a_cookie_and_the_mtu_that_got_through() {
    // 46 bytes of headers come on top of the padding
    for (padding, mtu) in [(1000, 1046u16), (1446, MAXIMUM_MTU), (64, MINIMUM_MTU)] {
        let raw = Raw::with_cookies(CookieMode::Active).await;
        raw.send(first_request(11, padding)).await;
        let mut expected = refusal(id::OPEN_CONNECTION_REPLY_1);
        expected.push(1);
        expected.extend(raw.cookie().to_be_bytes());
        expected.extend(mtu.to_be_bytes());
        assert_eq!(raw.receive().await, expected);

        let raw = Raw::with_cookies(CookieMode::Invalid).await;
        raw.send(first_request(11, padding)).await;
        let expected = [&refusal(id::OPEN_CONNECTION_REPLY_1)[..], &[0], &mtu.to_be_bytes()].concat();
        assert_eq!(raw.receive().await, expected);
    }
}

#[tokio::test]
async fn an_incompatible_client_learns_the_latest_version() {
    let config = ListenerConfig { supported_protocols: vec![9, 11], ..Default::default() };
    let raw = Raw::new(config, Handler::default()).await;
    raw.send(first_request(10, 64)).await;
    let expected = [&[id::INCOMPATIBLE_PROTOCOL_VERSION, 11], &MAGIC[..], &GUID.to_be_bytes()].concat();
    assert_eq!(raw.receive().await, expected);
}

#[tokio::test]
async fn a_banned_client_is_told() {
    let handler = Handler { banned: Some([127, 0, 0, 1].into()), ..Default::default() };
    let raw = Raw::new(ListenerConfig::default(), handler.clone()).await;
    raw.send(first_request(11, 64)).await;
    assert_eq!(raw.receive().await, refusal(id::CONNECTION_BANNED));
    assert_eq!(*handler.asked.lock().unwrap(), [(raw.address(), raw.address())]);
}

#[tokio::test]
async fn each_mode_takes_its_cookies() {
    // The signature is in the upper 24 bits
    let forge = |cookie: u32| cookie & 0xff | 0xabcd_ef00;
    for (mode, forged, garbage) in [
        (CookieMode::Active, false, false),
        (CookieMode::OffloadedPsk, false, false),
        (CookieMode::Offloaded, true, false),
        (CookieMode::Off, true, true),
    ] {
        for (index, accepted) in [(0, true), (1, forged), (2, garbage)] {
            let raw = Raw::with_cookies(mode).await;
            let old = Cookies::new(SECRET).generate(raw.address(), 11, unix_time() - 300_000);
            let cookie = [raw.cookie(), forge(raw.cookie()), old][index];
            raw.send(second_request(Some(cookie), MAXIMUM_MTU)).await;
            if accepted {
                assert_eq!(raw.receive().await[0], id::OPEN_CONNECTION_REPLY_2, "{mode:?} {index}");
            } else {
                raw.assert_silent().await;
            }
        }
    }
}

#[tokio::test]
async fn the_second_reply_confirms_address_and_mtu() {
    let raw = Raw::with_cookies(CookieMode::Active).await;
    raw.send(second_request(Some(raw.cookie()), 1234)).await;
    let port = raw.address().port().to_be_bytes();
    let expected = [
        &refusal(id::OPEN_CONNECTION_REPLY_2)[..],
        &[4, !127, !0, !0, !1, port[0], port[1]],
        &1234u16.to_be_bytes(),
        &[0],
    ];
    assert_eq!(raw.receive_offline().await, expected.concat());
}

#[tokio::test]
async fn an_mtu_out_of_range_is_refused() {
    let raw = Raw::with_cookies(CookieMode::Invalid).await;
    for mtu in [0, MINIMUM_MTU - 1, MAXIMUM_MTU + 1] {
        raw.send(second_request(None, mtu)).await;
        assert_eq!(raw.receive().await, refusal(id::ALREADY_CONNECTED));
    }
}

#[tokio::test]
async fn without_a_cookie_the_first_connection_stays() {
    for mode in [CookieMode::Invalid, CookieMode::Off] {
        let cookie = (mode == CookieMode::Off).then_some(1);
        let raw = Raw::with_cookies(mode).await;
        raw.send(second_request(cookie, MAXIMUM_MTU)).await;
        assert_eq!(raw.receive_offline().await[0], id::OPEN_CONNECTION_REPLY_2);
        raw.send(second_request(cookie, MAXIMUM_MTU)).await;
        assert_eq!(raw.receive_offline().await, refusal(id::ALREADY_CONNECTED));
    }
}

/// A real client asks again with a smaller MTU when an answer is late. Parts cut for the first one would not
/// reach it, or be cut off.
#[tokio::test]
async fn a_client_that_asks_again_gets_a_session_with_the_new_mtu() {
    let mut raw = Raw::with_cookies(CookieMode::Active).await;
    for mtu in [MAXIMUM_MTU, 1200, 576] {
        raw.send(second_request(Some(raw.cookie()), mtu)).await;
        assert_eq!(raw.receive_offline().await[0], id::OPEN_CONNECTION_REPLY_2);
    }
    raw.send(datagram(0, &connection_request(CLIENT_GUID, 0))).await;
    raw.send(datagram(1, &[id::NEW_INCOMING_CONNECTION])).await;
    let connection = timeout(SOON, raw.listener.accept()).await.unwrap().unwrap();
    assert_eq!(connection.max_message_size(), 2048 * (576 - 60));

    connection.send(vec![0xfe; 20_000].into(), Reliability::ReliableOrdered).unwrap();
    let mut parts = std::collections::HashSet::new();
    let mut index = 2;
    while parts.len() < 20_000usize.div_ceil(576 - 60) {
        let received = raw.receive().await;
        assert!(received.len() <= 576 - 28, "{} bytes", received.len());
        if received[0] & 0xc0 != 0x80 {
            continue;
        }
        if received[4] & 0x10 != 0 {
            parts.insert(received[4 + 3 + 3 + 4 + 6..][..4].to_vec());
        }
        // Acknowledge it, or no more would be sent
        raw.send(vec![0xc0, 0, 1, 1, received[1], received[2], received[3]]).await;
        index += 1;
    }
    assert!(index > 2);
}

#[tokio::test]
async fn the_connection_request_must_match() {
    for (guid, security, accepted) in [(CLIENT_GUID, 0, true), (CLIENT_GUID, 1, false), (1, 0, false)] {
        let raw = Raw::with_cookies(CookieMode::Invalid).await;
        raw.open(MAXIMUM_MTU).await;
        raw.send(datagram(0, &connection_request(guid, security))).await;
        if accepted {
            // Unreliable: 4 bytes of the datagram and 3 of the message before its content
            while raw.receive().await[7] != id::CONNECTION_REQUEST_ACCEPTED {}
        } else {
            // Named after the client, as in Java
            let refusal = [&[id::CONNECTION_REQUEST_FAILED], &MAGIC[..], &CLIENT_GUID.to_be_bytes()].concat();
            assert_eq!(raw.receive_offline().await, refusal);
            // Gone, so another try is not refused as connected
            raw.open(MAXIMUM_MTU).await;
        }
    }
}

#[tokio::test]
async fn holds_only_so_much_before_the_handshake_is_over() {
    // This sends more at once than the rate limit allows
    let config = ListenerConfig { cookie_mode: CookieMode::Invalid, packet_limit: 0, ..Default::default() };
    let mut raw = Raw::new(config, Handler::default()).await;
    raw.open(MAXIMUM_MTU).await;
    for index in 0..100 {
        raw.send(datagram(index, &[0xfe, index])).await;
    }
    raw.send(datagram(100, &connection_request(CLIENT_GUID, 0))).await;
    raw.send(datagram(101, &[id::NEW_INCOMING_CONNECTION])).await;
    let connection = timeout(SOON, raw.listener.accept()).await.unwrap().unwrap();
    for index in 0..100 {
        assert_eq!(connection.recv().await.unwrap()[..], [0xfe, index]);
    }
    connection.close().await;

    raw.open(MAXIMUM_MTU).await;
    for index in 0..129 {
        raw.send(datagram(index, &[0xfe, index])).await;
    }
    // It says goodbye, and is open for another try
    while raw.receive().await.last() != Some(&id::DISCONNECTION_NOTIFICATION) {}
    tokio::time::sleep(QUIET).await;
    raw.open(MAXIMUM_MTU).await;
}

#[tokio::test]
async fn blocks_who_sends_too_much() {
    let config = ListenerConfig { packet_limit: 20, ..Default::default() };
    let raw = Raw::new(config, Handler::default()).await;
    let ping = [&[id::UNCONNECTED_PING; 9], &MAGIC[..]].concat();
    for _ in 0..500 {
        raw.send(ping.clone()).await;
    }
    tokio::time::sleep(QUIET).await;
    let mut buffer = [0; 2048];
    while raw.socket.try_recv(&mut buffer).is_ok() {}
    raw.send(ping).await;
    raw.assert_silent().await;
    // Others are not affected
    Client::default().connect(raw.listener.address()).await.unwrap();
}

/// As HAProxy forwards UDP: the first datagram brings the header.
#[tokio::test]
async fn learns_the_client_behind_a_proxy() {
    let client_address: SocketAddr = "8.8.8.8:12345".parse().unwrap();
    let prefix = [0x0d, 0x0a, 0x0d, 0x0a, 0x00, 0x0d, 0x0a, 0x51, 0x55, 0x49, 0x54, 0x0a];
    let local = [&prefix[..], &[0x20, 0, 0, 0]].concat();
    let header = [&prefix[..], &[0x21, 0x12, 0, 12, 8, 8, 8, 8, 127, 0, 0, 1, 0x30, 0x39, 0x4a, 0xbc]].concat();
    // The same with IPv6 addresses that stand for these
    let mapped = |ip: [u8; 4]| [&[0; 10][..], &[0xff; 2], &ip].concat();
    let mapped_header =
        [&prefix[..], &[0x21, 0x22, 0, 36], &mapped([8, 8, 8, 8]), &mapped([127, 0, 0, 1]), &[0x30, 0x39, 0x4a, 0xbc]]
            .concat();
    for (local_first, header) in [(false, &header), (true, &header), (false, &mapped_header)] {
        let handler = Handler::default();
        let config = ListenerConfig { proxy_protocol: true, ..Default::default() };
        let mut raw = Raw::new(config, handler.clone()).await;
        raw.send(first_request(11, 64)).await;
        raw.assert_silent().await; // Nobody knows who sent it
        if local_first {
            raw.send([&local[..], &first_request(11, 64)].concat()).await;
            raw.assert_silent().await;
        }
        raw.send([&header[..], &first_request(11, 1000)].concat()).await;
        let reply = raw.receive().await;
        assert_eq!(reply[0], id::OPEN_CONNECTION_REPLY_1);
        assert_eq!(*handler.asked.lock().unwrap(), [(raw.address(), client_address)]);

        raw.send(second_request(Some(raw.cookie()), MAXIMUM_MTU)).await;
        assert_eq!(raw.receive_offline().await[0], id::OPEN_CONNECTION_REPLY_2);
        raw.send(datagram(0, &connection_request(CLIENT_GUID, 0))).await;
        raw.send(datagram(1, &[id::NEW_INCOMING_CONNECTION])).await;
        let connection = timeout(SOON, raw.listener.accept()).await.unwrap().unwrap();
        assert_eq!((connection.remote(), connection.proxy()), (client_address, Some(raw.address())));
        raw.send(datagram(2, &[id::DISCONNECTION_NOTIFICATION])).await;
        assert_eq!(connection.wait_closed().await, DisconnectReason::ClosedByRemotePeer);
    }
}

/// Anybody could use up the room for the clients of proxies otherwise
#[tokio::test]
async fn nobody_but_a_proxy_tells_the_address_of_a_client() {
    let header = [
        0x0d, 0x0a, 0x0d, 0x0a, 0x00, 0x0d, 0x0a, 0x51, 0x55, 0x49, 0x54, 0x0a, 0x21, 0x12, 0, 12, 8, 8, 8, 8, 127, 0,
        0, 1, 0x30, 0x39, 0x4a, 0xbc,
    ];
    let handler = Handler { no_proxy: Some("127.0.0.1".parse().unwrap()), ..Default::default() };
    let raw = Raw::new(ListenerConfig { proxy_protocol: true, ..Default::default() }, handler.clone()).await;
    raw.send([&header[..], &first_request(11, 1000)].concat()).await;
    raw.assert_silent().await;
    // Its header isn't remembered either
    raw.send(first_request(11, 1000)).await;
    raw.assert_silent().await;
    assert!(handler.asked.lock().unwrap().is_empty());
}

/// Breaks on what the first client asks.
#[derive(Default)]
struct Broken(std::sync::atomic::AtomicUsize);

impl ServerHandler for Broken {
    fn ping(&self, _guid: u64, _client: SocketAddr) -> String {
        assert!(self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed) > 0, "the first ping breaks on purpose");
        "MCPE".to_owned()
    }
}

#[tokio::test]
async fn a_panic_of_the_handler_does_not_end_the_server() {
    let config = ListenerConfig { guid: GUID, ..Default::default() };
    let listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config, Broken::default()).await.unwrap();
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    socket.connect(listener.address()).await.unwrap();
    let raw = Raw { listener, socket };
    let mut ping = vec![id::UNCONNECTED_PING];
    ping.extend(1u64.to_be_bytes());
    ping.extend(MAGIC);
    ping.extend(CLIENT_GUID.to_be_bytes());
    raw.send(ping.clone()).await;
    raw.assert_silent().await;
    raw.send(ping).await;
    assert_eq!(raw.receive().await[0], id::UNCONNECTED_PONG);
}
