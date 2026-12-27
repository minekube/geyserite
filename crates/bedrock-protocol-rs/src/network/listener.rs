//! Accepts Bedrock clients over RakNet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/BedrockPong.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-connection/src/main/java/org/cloudburstmc/protocol/bedrock/BedrockPong.java

use std::net::{IpAddr, SocketAddr};

use rak_rs::{ListenerConfig, ServerHandler};

use super::nethernet::ServerStatus;
use super::{Connection, ConnectionError};

/// How a RakNet server works and what it says about itself.
pub struct RakNetConfig {
    pub transport: ListenerConfig,
    /// The port clients are told to join, which port forwarding can change. 0 for the one it listens on.
    pub broadcast_port: u16,
    /// Answers a ping of this client. Must not block, like `accepts`.
    pub status: Box<dyn Fn(SocketAddr) -> ServerStatus + Send + Sync>,
    /// Whether this address is a proxy that may tell the client's. Only asked with PROXY protocol.
    pub is_proxy: Box<dyn Fn(IpAddr) -> bool + Send + Sync>,
    /// Whether a client may connect: the address that sends, which can be a proxy, and the client's.
    pub accepts: Box<dyn Fn(SocketAddr, SocketAddr) -> bool + Send + Sync>,
}

/// Accepts Bedrock clients over RakNet from when it is bound until it is closed or dropped.
pub struct Listener {
    inner: rak_rs::Listener,
}

impl Listener {
    pub async fn bind(address: SocketAddr, config: RakNetConfig) -> Result<Self, ConnectionError> {
        let RakNetConfig { transport, broadcast_port, status, is_proxy, accepts } = config;
        let broadcast_port = if broadcast_port == 0 { address.port() } else { broadcast_port };
        let handler = Handler { broadcast_port, status, is_proxy, accepts };
        Ok(Self { inner: rak_rs::Listener::bind(address, transport, handler).await? })
    }

    /// The next client whose handshake is over.
    ///
    /// Its address is not logged here, as only the embedding server knows whether it may be.
    pub async fn accept(&mut self) -> Result<Connection, ConnectionError> {
        self.inner.accept().await.map(Connection::from_rak).ok_or(ConnectionError::Closed)
    }

    /// How many sockets share the port.
    pub fn sockets(&self) -> usize {
        self.inner.sockets()
    }

    /// Where it listens.
    pub fn address(&self) -> SocketAddr {
        self.inner.address()
    }

    /// Disconnects everyone and returns once the port is free.
    pub async fn close(self) {
        self.inner.close().await;
    }
}

struct Handler {
    broadcast_port: u16,
    status: Box<dyn Fn(SocketAddr) -> ServerStatus + Send + Sync>,
    is_proxy: Box<dyn Fn(IpAddr) -> bool + Send + Sync>,
    accepts: Box<dyn Fn(SocketAddr, SocketAddr) -> bool + Send + Sync>,
}

impl ServerHandler for Handler {
    fn ping(&self, guid: u64, client: SocketAddr) -> String {
        let status = (self.status)(client);
        let port = self.broadcast_port;
        // The game mode can only be Survival or Creative as of 1.16.210.59, and the 1 after it says
        // that Nintendo Switch players may join
        format!(
            "MCPE;{};{};{};{};{};{guid};{};Survival;1;{port};{port};",
            status.motd, status.protocol, status.version, status.players, status.max_players, status.sub_motd,
        )
    }

    fn is_proxy(&self, sender: IpAddr) -> bool {
        (self.is_proxy)(sender)
    }

    fn accepts(&self, sender: SocketAddr, client: SocketAddr) -> bool {
        (self.accepts)(sender, client)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::testing::slow_path;
    use super::*;
    use bytes::Bytes;
    use rak_rs::{Client, DisconnectReason, Reliability};
    use tokio::net::UdpSocket;

    fn config(broadcast_port: u16) -> RakNetConfig {
        RakNetConfig {
            transport: ListenerConfig { guid: 77, ..Default::default() },
            broadcast_port,
            status: Box::new(|client| ServerStatus {
                motd: format!("for {}", client.port()),
                sub_motd: "Geyser".to_owned(),
                protocol: 975,
                version: "1.26.30".to_owned(),
                players: 1,
                max_players: 2,
                self_signed_auth: false,
            }),
            is_proxy: Box::new(|_| true),
            accepts: Box::new(|_, _| true),
        }
    }

    #[tokio::test]
    async fn only_allowed_proxies_get_an_answer() {
        let header = [
            0x0d, 0x0a, 0x0d, 0x0a, 0x00, 0x0d, 0x0a, 0x51, 0x55, 0x49, 0x54, 0x0a, 0x21, 0x12, 0, 12, 8, 8, 8, 8, 127,
            0, 0, 1, 0x30, 0x39, 0x4a, 0xbc,
        ];
        let magic = [0, 255, 255, 0, 254, 254, 254, 254, 253, 253, 253, 253, 18, 52, 86, 120];
        let ping = [&header[..], &[0x01], &[0; 8], &magic, &[0; 8]].concat();
        for allowed in [true, false] {
            let mut config = config(0);
            config.transport.proxy_protocol = true;
            config.is_proxy = Box::new(move |sender| allowed && sender.is_loopback());
            let listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config).await.unwrap();
            let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            client.send_to(&ping, listener.address()).await.unwrap();
            let mut pong = [0; 512];
            let time = if allowed { Duration::from_secs(5) } else { Duration::from_millis(200) };
            assert_eq!(tokio::time::timeout(time, client.recv(&mut pong)).await.is_ok(), allowed);
        }
    }

    #[tokio::test]
    async fn answers_every_ping_with_the_current_status() {
        let listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config(19133)).await.unwrap();
        let mut ping = vec![0x01];
        ping.extend(1234u64.to_be_bytes());
        ping.extend([0, 255, 255, 0, 254, 254, 254, 254, 253, 253, 253, 253, 18, 52, 86, 120]);
        ping.extend(7u64.to_be_bytes());
        for _ in 0..2 {
            let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
            client.send_to(&ping, listener.address()).await.unwrap();
            let mut pong = [0; 512];
            let length = client.recv(&mut pong).await.unwrap();
            assert_eq!(pong[0], 0x1c);
            assert_eq!(pong[1..9], 1234u64.to_be_bytes());
            let status = std::str::from_utf8(&pong[35..length]).unwrap();
            let port = client.local_addr().unwrap().port();
            assert_eq!(status, format!("MCPE;for {port};975;1.26.30;1;2;77;Geyser;Survival;1;19133;19133;"));
        }
    }

    #[tokio::test]
    async fn only_a_client_that_knows_the_key_sends_something_encrypted() {
        let mut listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config(0)).await.unwrap();
        let client = Client::default();
        let (client, server) = tokio::join!(client.connect(listener.address()), listener.accept());
        let (client, server) = (Connection::from_rak(client.unwrap()), server.unwrap());
        let packet = Bytes::from_static(b"\x04");

        client.send_raw(packet.clone()).await.unwrap();
        assert_eq!(server.recv_raw().await.unwrap(), std::slice::from_ref(&packet));
        assert!(!server.has_received_encrypted());

        server.enable_encryption([7; 32]).unwrap();
        client.send_raw(packet.clone()).await.unwrap();
        assert!(server.recv_raw().await.is_err(), "it isn't encrypted");
        assert!(!server.has_received_encrypted());

        let client = Client::default();
        let (client, server) = tokio::join!(client.connect(listener.address()), listener.accept());
        let (client, server) = (Connection::from_rak(client.unwrap()), server.unwrap());
        for connection in [&client, &server] {
            connection.enable_encryption([7; 32]).unwrap();
        }
        client.send_raw(packet.clone()).await.unwrap();
        assert_eq!(server.recv_raw().await.unwrap(), [packet]);
        assert!(server.has_received_encrypted());
    }

    #[tokio::test]
    async fn carries_batches_both_ways_and_tells_why_it_ended() {
        let mut listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config(0)).await.unwrap();
        let client = Client::default();
        let (client, server) = tokio::join!(client.connect(listener.address()), listener.accept());
        let (client, server) = (client.unwrap(), server.unwrap());
        assert!(server.uses_bedrock_encryption());

        client.send(Bytes::from_static(b"\xfe\x03\x01\x02\x03"), Reliability::ReliableOrdered).unwrap();
        assert_eq!(server.recv_raw().await.unwrap(), [Bytes::from_static(b"\x01\x02\x03")]);
        // Far more than one datagram
        let large = Bytes::from(vec![7; 100_000]);
        server.send_raw(large.clone()).await.unwrap();
        let batch = client.recv().await.unwrap();
        assert_eq!(batch[0], 0xfe);
        assert_eq!(batch.slice(4..), large);

        client.send(Bytes::from_static(b"\xfe\x01\x09"), Reliability::ReliableOrdered).unwrap();
        client.close().await;
        assert_eq!(server.recv_raw().await.unwrap(), [Bytes::from_static(b"\x09")]);
        assert!(matches!(server.recv_raw().await, Err(ConnectionError::Closed)));
        assert_eq!(server.disconnect_reason(), Some(DisconnectReason::ClosedByRemotePeer));
    }

    #[tokio::test]
    async fn a_message_without_the_frame_id_is_broken() {
        let mut listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config(0)).await.unwrap();
        let client = Client::default();
        let (client, server) = tokio::join!(client.connect(listener.address()), listener.accept());
        let (client, server) = (client.unwrap(), server.unwrap());
        client.send(Bytes::from_static(b"\xfd\x01\x09"), Reliability::ReliableOrdered).unwrap();
        assert!(matches!(server.recv_raw().await, Err(ConnectionError::InvalidPacket(_))));

        // And whatever comes later can be thrown away
        client.send(Bytes::from_static(b"\xfd\x01\x09"), Reliability::ReliableOrdered).unwrap();
        client.close().await;
        server.discard().await;
        assert!(server.is_closed());
    }

    #[tokio::test]
    async fn reads_who_sent_a_packet_apart_from_its_id() {
        let mut listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config(0)).await.unwrap();
        let client = Client::default();
        let (client, server) = tokio::join!(client.connect(listener.address()), listener.accept());
        let (client, server) = (client.unwrap(), server.unwrap());
        // Packet 1 of the first player, of the second one, and for the second one
        let batch = b"\xfe\x02\x01\x07\x03\x81\x08\x08\x03\x81\x20\x09";
        client.send(Bytes::from_static(batch), Reliability::ReliableOrdered).unwrap();
        assert_eq!(server.recv().await.unwrap(), [(1, Bytes::from_static(b"\x07")), (1, Bytes::from_static(b"\x08"))]);
    }

    #[tokio::test]
    async fn measures_how_long_the_way_to_the_client_takes() {
        let mut listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config(0)).await.unwrap();
        let path = slow_path(listener.address(), Duration::from_millis(30)).await;
        let client = Client::default();
        let (client, server) = tokio::join!(client.connect(path), listener.accept());
        let (_client, server) = (client.unwrap(), server.unwrap());
        while server.ping().is_zero() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!((60..1000).contains(&server.ping().as_millis()), "{:?}", server.ping());
    }

    #[tokio::test]
    async fn tells_no_reason_when_this_side_closes() {
        let mut listener = Listener::bind("127.0.0.1:0".parse().unwrap(), config(0)).await.unwrap();
        let client = Client::default();
        let (client, server) = tokio::join!(client.connect(listener.address()), listener.accept());
        let (client, server) = (client.unwrap(), server.unwrap());
        server.close().await;
        assert_eq!(client.wait_closed().await, DisconnectReason::ClosedByRemotePeer);
        assert_eq!(server.disconnect_reason(), None);
        listener.close().await;
    }
}
