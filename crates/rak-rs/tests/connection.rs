//! Clients and servers over real UDP sockets on localhost.
//!
//! Ported from: org/cloudburstmc/netty/RakTests.java, RakThrottleTests.java
//! Link: https://github.com/CloudburstMC/Network/tree/develop/transport-raknet/src/test/java/org/cloudburstmc/netty

#![expect(clippy::unwrap_used, reason = "it is a test")]

use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use rak_rs::client::ConnectError;
use rak_rs::protocol::{MAXIMUM_MTU, MINIMUM_MTU};
use rak_rs::{
    Client, Connection, CookieMode, DisconnectReason, Listener, ListenerConfig, Reliability, SendError, ServerHandler,
    Throttle,
};
use tokio::net::UdpSocket;
use tokio::task::JoinSet;
use tokio::time::timeout;

const SOON: Duration = Duration::from_secs(5);

struct Quiet;

impl ServerHandler for Quiet {
    fn ping(&self, _: u64, _: SocketAddr) -> String {
        "MCPE;test".to_owned()
    }
}

async fn listen(config: ListenerConfig) -> Listener {
    Listener::bind((Ipv4Addr::LOCALHOST, 0).into(), config, Quiet).await.unwrap()
}

async fn connected(mtu: u16) -> (Listener, Connection, Connection) {
    let mut listener = listen(ListenerConfig::default()).await;
    let client = Client { mtu_sizes: vec![mtu], ..Default::default() };
    let client = client.connect(listener.address()).await.unwrap();
    let server = timeout(SOON, listener.accept()).await.unwrap().unwrap();
    (listener, client, server)
}

/// Different bytes everywhere, so that parts in the wrong place are noticed.
fn message(length: usize) -> Bytes {
    (0..length).map(|at| if at == 0 { 0xfe } else { (at ^ at >> 8 ^ at >> 16) as u8 }).collect()
}

#[tokio::test]
async fn a_peer_that_sends_more_than_is_read_has_to_wait() {
    const LIMIT: usize = 2 * 1024 * 1024;
    // Less than what may wait for a message that got lost, which has a limit of its own
    const MESSAGES: usize = 50;
    // Or it stops the client before
    let mut listener = listen(ListenerConfig { packet_limit: 0, ..Default::default() }).await;
    let client = Client::default().connect(listener.address()).await.unwrap();
    let server = timeout(SOON, listener.accept()).await.unwrap().unwrap();
    let send = || (0..MESSAGES).for_each(|_| client.send(message(100_000), Reliability::ReliableOrdered).unwrap());
    let is_full = async {
        while server.unread_bytes() <= LIMIT {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    send();
    let a_while = Duration::from_secs(30);
    timeout(a_while, is_full).await.unwrap();
    // The other direction still works, as acknowledgements arrive
    server.send(message(100_000), Reliability::ReliableOrdered).unwrap();
    assert_eq!(timeout(SOON, client.recv()).await.unwrap().unwrap(), message(100_000));
    tokio::time::sleep(Duration::from_secs(1)).await;
    // What waited behind a lost part comes at once, so it can be more than the limit, but not everything
    assert!(server.unread_bytes() < LIMIT + 2_000_000, "{}", server.unread_bytes());
    // Nothing is lost once somebody reads
    for _ in 0..MESSAGES {
        assert_eq!(timeout(a_while, server.recv()).await.unwrap().unwrap(), message(100_000));
    }
    send();
    let reason = timeout(a_while, server.wait_closed()).await.unwrap();
    assert_eq!(reason, DisconnectReason::QueueTooLong);
}

#[tokio::test]
async fn connects_with_and_without_cookies_over_both_ip_versions() {
    for ip in [Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()] {
        for cookie_mode in [CookieMode::Active, CookieMode::Invalid] {
            let config = ListenerConfig { cookie_mode, ..Default::default() };
            let mut listener = Listener::bind(SocketAddr::new(ip, 0), config, Quiet).await.unwrap();
            let client = Client::default().connect(listener.address()).await.unwrap();
            let server = timeout(SOON, listener.accept()).await.unwrap().unwrap();
            assert_eq!(server.remote().ip(), ip);
            assert_eq!(server.proxy(), None);
            client.send(message(100_000), Reliability::ReliableOrdered).unwrap();
            assert_eq!(timeout(SOON, server.recv()).await.unwrap().unwrap(), message(100_000));
        }
    }
}

/// Every MTU a client may have, as a wrong one cuts off the parts of split messages.
#[tokio::test]
async fn split_messages_come_back_whole_at_every_mtu() {
    let mut echoes = JoinSet::new();
    for mtu in (MINIMUM_MTU..=MAXIMUM_MTU).filter(|mtu| mtu % 12 == 0 || *mtu == MAXIMUM_MTU) {
        echoes.spawn(async move {
            let (_listener, client, server) = connected(mtu).await;
            assert_eq!(client.max_message_size(), 2048 * (usize::from(mtu) - 60));
            assert_eq!(server.max_message_size(), client.max_message_size());
            let sent = message(usize::from(mtu) * 16);
            client.send(sent.clone(), Reliability::ReliableOrdered).unwrap();
            let echoed = timeout(SOON, server.recv()).await.unwrap().unwrap();
            server.send(echoed, Reliability::ReliableOrdered).unwrap();
            assert!(timeout(SOON, client.recv()).await.unwrap().unwrap() == sent, "MTU {mtu}");
        });
    }
    while let Some(echo) = echoes.join_next().await {
        echo.unwrap();
    }
}

/// Offers of a Bedrock client start with 1492 bytes, which is more than the server takes.
#[tokio::test]
async fn a_client_that_offers_more_gets_the_largest_mtu() {
    let (_listener, client, server) = connected(1492).await;
    assert_eq!(client.max_message_size(), 2048 * (1400 - 60));
    server.send(message(3_000_000 / 2), Reliability::ReliableOrdered).unwrap();
    assert_eq!(timeout(SOON, client.recv()).await.unwrap().unwrap(), message(3_000_000 / 2));
}

#[tokio::test]
async fn a_burst_of_large_messages_arrives_in_order() {
    let (_listener, client, server) = connected(MAXIMUM_MTU).await;
    for length in 1..=300 {
        server.send(message(length * 100), Reliability::ReliableOrdered).unwrap();
    }
    for length in 1..=300 {
        assert_eq!(timeout(SOON, client.recv()).await.unwrap().unwrap().len(), length * 100);
    }
}

#[tokio::test]
async fn either_side_can_disconnect() {
    for by_server in [true, false] {
        let (_listener, client, server) = connected(MAXIMUM_MTU).await;
        let (leaving, left) = if by_server { (server, client) } else { (client, server) };
        leaving.send(message(10), Reliability::ReliableOrdered).unwrap();
        // Twice at once, both wait for the end
        timeout(SOON, async { tokio::join!(leaving.close(), leaving.close()) }).await.unwrap();
        leaving.close().await;
        assert_eq!(leaving.disconnect_reason(), Some(DisconnectReason::Disconnected));
        assert_eq!(leaving.send(message(10), Reliability::ReliableOrdered), Err(SendError::Closed));

        assert_eq!(timeout(SOON, left.wait_closed()).await.unwrap(), DisconnectReason::ClosedByRemotePeer);
        // What was said before goodbye can still be read
        assert!(left.is_closed() && !left.is_exhausted());
        assert_eq!(left.recv().await, Some(message(10)));
        assert_eq!(left.recv().await, None);
        assert!(left.is_exhausted());
    }
}

#[tokio::test]
async fn dropping_a_connection_disconnects() {
    let (_listener, client, server) = connected(MAXIMUM_MTU).await;
    drop(server);
    assert_eq!(timeout(SOON, client.wait_closed()).await.unwrap(), DisconnectReason::ClosedByRemotePeer);
}

#[tokio::test]
async fn closing_the_listener_disconnects_everyone_and_frees_the_port() {
    let (listener, client, server) = connected(MAXIMUM_MTU).await;
    let address = listener.address();
    timeout(SOON, listener.close()).await.unwrap();
    assert_eq!(server.disconnect_reason(), Some(DisconnectReason::ShuttingDown));
    assert_eq!(timeout(SOON, client.wait_closed()).await.unwrap(), DisconnectReason::ClosedByRemotePeer);
    Listener::bind(address, ListenerConfig::default(), Quiet).await.unwrap();
}

#[tokio::test]
async fn an_oversized_message_fails_without_stalling_the_session() {
    let (_listener, client, server) = connected(MAXIMUM_MTU).await;
    let max = server.max_message_size();
    assert_eq!(
        server.send(message(max + 1), Reliability::ReliableOrdered),
        Err(SendError::TooLarge { size: max + 1, max })
    );
    server.send(message(max), Reliability::ReliableOrdered).unwrap();
    assert_eq!(timeout(SOON * 2, client.recv()).await.unwrap().unwrap().len(), max);
}

#[tokio::test]
async fn measures_the_round_trip() {
    let (_listener, client, server) = connected(MAXIMUM_MTU).await;
    tokio::time::sleep(Duration::from_millis(2200)).await;
    assert!(client.ping() < Duration::from_secs(1) && server.ping() < Duration::from_secs(1));
    assert!(!client.is_closed() && !server.is_closed());
}

#[tokio::test]
async fn steps_down_to_an_mtu_that_gets_through() {
    let mut listener = listen(ListenerConfig::default()).await;
    let largest = Arc::new(AtomicU32::new(0));
    // A network whose links take 1200 bytes at most
    let path = relay(listener.address(), {
        let largest = largest.clone();
        move |datagram, _| {
            if datagram.len() + 28 <= 1200 {
                largest.fetch_max(datagram.len() as u32 + 28, Ordering::Relaxed);
                vec![datagram.to_vec()]
            } else {
                Vec::new()
            }
        }
    })
    .await;
    let client = Client { time_between_attempts: Duration::from_millis(50), ..Default::default() };
    let client = client.connect(path).await.unwrap();
    let server = timeout(SOON, listener.accept()).await.unwrap().unwrap();
    server.send(message(200_000), Reliability::ReliableOrdered).unwrap();
    assert_eq!(timeout(SOON, client.recv()).await.unwrap().unwrap(), message(200_000));
    assert_eq!(largest.load(Ordering::Relaxed), 1200);
}

#[tokio::test]
async fn connects_although_the_session_begins_before_the_last_reply() {
    let mut listener = listen(ListenerConfig::default()).await;
    let mut replies = 0;
    let path = relay(listener.address(), move |datagram, from_server| {
        replies += u32::from(from_server);
        match replies {
            // Packets of a session, and an empty datagram, instead of the first replies
            1 if from_server => vec![vec![0x84, 0, 0, 0, 0x40, 0, 0x90, 0, 0, 0, 9]],
            2 if from_server => vec![Vec::new()],
            3 | 4 if from_server => vec![vec![0xc0, 0, 1, 1, 0, 0, 0], datagram.to_vec()],
            _ => vec![datagram.to_vec()],
        }
    })
    .await;
    let client = Client { time_between_attempts: Duration::from_millis(50), ..Default::default() };
    let client = timeout(SOON, client.connect(path)).await.unwrap().unwrap();
    let server = timeout(SOON, listener.accept()).await.unwrap().unwrap();
    server.send(message(5_000), Reliability::ReliableOrdered).unwrap();
    assert_eq!(timeout(SOON, client.recv()).await.unwrap().unwrap(), message(5_000));
}

#[tokio::test]
async fn a_lossy_network_loses_nothing() {
    let mut listener = listen(ListenerConfig::default()).await;
    let lossy = Arc::new(AtomicBool::new(false));
    let mut count = 0u32;
    let path = relay(listener.address(), {
        let lossy = lossy.clone();
        move |datagram, _| {
            // RakNet confirms the connection request only once, and unreliably
            count += u32::from(lossy.load(Ordering::Relaxed));
            match count {
                0 => vec![datagram.to_vec()],
                // Every ninth is lost, and every seventh arrives twice
                count if count % 9 == 0 => Vec::new(),
                count if count % 7 == 0 => vec![datagram.to_vec(); 2],
                _ => vec![datagram.to_vec()],
            }
        }
    })
    .await;
    let client = Client::default().connect(path).await.unwrap();
    lossy.store(true, Ordering::Relaxed);
    let server = timeout(SOON, listener.accept()).await.unwrap().unwrap();
    for length in [1, 5_000, 200_000, 3, 70_000] {
        server.send(message(length), Reliability::ReliableOrdered).unwrap();
    }
    for length in [1, 5_000, 200_000, 3, 70_000] {
        assert_eq!(timeout(SOON * 4, client.recv()).await.unwrap().unwrap(), message(length));
    }
}

/// Forwards datagrams both ways as `path` says, which is told whether the server sent it.
async fn relay(server: SocketAddr, mut path: impl FnMut(&[u8], bool) -> Vec<Vec<u8>> + Send + 'static) -> SocketAddr {
    let (front, back) = (UdpSocket::bind("127.0.0.1:0").await.unwrap(), UdpSocket::bind("127.0.0.1:0").await.unwrap());
    let address = front.local_addr().unwrap();
    tokio::spawn(async move {
        let mut client = None;
        let (mut from_client, mut from_server) = ([0; 2048], [0; 2048]);
        loop {
            tokio::select! {
                Ok((length, sender)) = front.recv_from(&mut from_client) => {
                    client = Some(sender);
                    for datagram in path(&from_client[..length], false) {
                        back.send_to(&datagram, server).await.unwrap();
                    }
                }
                Ok((length, _)) = back.recv_from(&mut from_server) => {
                    for datagram in path(&from_server[..length], true) {
                        front.send_to(&datagram, client.unwrap()).await.unwrap();
                    }
                }
            }
        }
    });
    address
}

#[tokio::test]
async fn gives_up_on_a_server_that_never_answers() {
    let silent = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let client = Client { connect_timeout: Duration::from_millis(300), ..Default::default() };
    let error = client.connect(silent.local_addr().unwrap()).await.err().unwrap();
    assert!(matches!(error, ConnectError::TimedOut), "{error}");
}

#[tokio::test]
async fn ends_ten_seconds_after_the_client_went_silent() {
    let mut listener = listen(ListenerConfig::default()).await;
    let alive = Arc::new(AtomicBool::new(true));
    let passing = alive.clone();
    let address =
        relay(
            listener.address(),
            move |datagram, _| {
                if passing.load(Ordering::Relaxed) {
                    vec![datagram.to_vec()]
                } else {
                    vec![]
                }
            },
        )
        .await;
    let _client = Client::default().connect(address).await.unwrap();
    let server = timeout(SOON, listener.accept()).await.unwrap().unwrap();
    alive.store(false, Ordering::Relaxed);
    let silent = std::time::Instant::now();
    // A game goes on sending, which must not count as a sign of life
    while server.disconnect_reason().is_none() {
        let _ = server.send(message(5000), Reliability::ReliableOrdered);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(server.disconnect_reason(), Some(DisconnectReason::TimedOut));
    let waited = silent.elapsed().as_millis();
    // The last sign of life may be one ping older than the silence
    assert!((7_500..=11_000).contains(&waited), "{waited} ms");
}

#[tokio::test]
async fn a_client_of_another_version_is_told() {
    let listener = listen(ListenerConfig::default()).await;
    let client = Client { protocol_version: 10, ..Default::default() };
    let error = client.connect(listener.address()).await.err().unwrap();
    assert!(matches!(error, ConnectError::Refused(DisconnectReason::IncompatibleProtocolVersion)), "{error}");
}

#[tokio::test]
async fn throttles_the_connections_of_one_address() {
    let window = Duration::from_millis(500);
    let throttle = Throttle { max_connections: 3, max_connects: 1, window };
    let mut listener = listen(ListenerConfig { throttle: Some(throttle), ..Default::default() }).await;
    let client = Client { max_denials: 1, ..Default::default() };
    let mut open = Vec::new();
    for round in 0..4 {
        let first = client.connect(listener.address()).await;
        assert_eq!(first.is_ok(), round < 3, "three at once");
        open.extend(first.ok());
        let second = client.connect(listener.address()).await.err().unwrap();
        assert!(matches!(second, ConnectError::Refused(DisconnectReason::AlreadyConnected)), "{second}");
        tokio::time::sleep(window).await;
    }
    for connection in open {
        let server = timeout(SOON, listener.accept()).await.unwrap().unwrap();
        connection.close().await;
        timeout(SOON, server.wait_closed()).await.unwrap();
    }
    client.connect(listener.address()).await.unwrap();
}

/// Ported from: `Bootstraps` and `RaknetServer.bind` of Geyser, with `Geyser.ListenCount`
#[cfg(unix)]
#[tokio::test]
async fn several_sockets_share_a_port_and_all_of_them_close() {
    const CLIENTS: usize = 24;
    // One address may not open that many otherwise
    let config = ListenerConfig { sockets: 4, throttle: None, packet_limit: 0, ..Default::default() };
    let mut listener = listen(config).await;
    let address = listener.address();
    assert_eq!(listener.sockets(), 4);
    // Nobody else gets the port, as long as they don't want to share it
    assert!(UdpSocket::bind(address).await.is_err());

    let mut clients = JoinSet::new();
    for _ in 0..CLIENTS {
        clients.spawn(async move { Client::default().connect(address).await.unwrap() });
    }
    let mut servers = Vec::new();
    while servers.len() < CLIENTS {
        servers.push(timeout(SOON, listener.accept()).await.unwrap().unwrap());
    }
    let clients = clients.join_all().await;
    for client in &clients {
        client.send(message(3000), Reliability::ReliableOrdered).unwrap();
    }
    for server in &servers {
        assert_eq!(timeout(SOON, server.recv()).await.unwrap().unwrap(), message(3000));
    }

    timeout(SOON, listener.close()).await.unwrap();
    for client in &clients {
        assert!(timeout(SOON, client.recv()).await.unwrap().is_none());
    }
    UdpSocket::bind(address).await.unwrap();
}
