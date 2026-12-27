//! Individual Bedrock client connection

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bytes::{Buf, Bytes, BytesMut};
use rak_rs::{Connection as RakConnection, DisconnectReason, Reliability, Statistics as RakNetStats};
use tracing::{debug, trace, warn};

use super::encryption::{BedrockEncryption, CHECKSUM_SIZE};
use super::error::ConnectionError;
use super::nethernet::{NetherNetChannel, NetherNetStats, SourcedAddress};
use super::packet_codec::{size_in_batch, PacketCodec};
use super::traffic::Traffic;
use crate::packet::VersionedPacket;
use crate::types::{VarIntRead, VarIntWrite};

/// What carries the batches of one client.
///
/// Sessions do not see which one it is. Everything that differs is decided here and where a login
/// is bound to its transport, see [`Connection::verify_transport_identity`].
enum Transport {
    RakNet(RakConnection),
    NetherNet(NetherNetChannel),
}

impl Transport {
    /// The byte ahead of every batch that sets it apart from RakNet's own messages.
    ///
    /// Ported from: org/geysermc/geyser/network/bedrock/nethernet/codec/NetherNetFrameCodec.java
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/codec/NetherNetFrameCodec.java
    fn frame_id(&self) -> Option<u8> {
        match self {
            Self::RakNet(_) => Some(0xFE),
            Self::NetherNet(_) => None,
        }
    }

    /// Hands a message over to be sent after those before it, without waiting for anything.
    fn send(&self, message: Bytes) -> Result<(), ConnectionError> {
        match self {
            Self::RakNet(connection) => Ok(connection.send(message, Reliability::ReliableOrdered)?),
            Self::NetherNet(channel) => channel.send(message),
        }
    }

    /// The next message, or `None` once the transport is closed.
    async fn recv(&self) -> Option<Bytes> {
        match self {
            Self::RakNet(connection) => connection.recv().await,
            Self::NetherNet(channel) => channel.recv().await,
        }
    }

    fn max_message_size(&self) -> usize {
        match self {
            Self::RakNet(connection) => connection.max_message_size(),
            Self::NetherNet(channel) => channel.max_message_size(),
        }
    }

    /// Whether nothing more can be received. What a client sent right before it left still can be.
    fn is_exhausted(&self) -> bool {
        match self {
            Self::RakNet(connection) => connection.is_exhausted(),
            Self::NetherNet(channel) => channel.is_exhausted(),
        }
    }

    async fn close(&self) {
        match self {
            Self::RakNet(connection) => connection.close().await,
            Self::NetherNet(channel) => channel.close().await,
        }
    }
}

/// How many bytes packets have with their lengths, and how many there are
fn contents(packets: &[Bytes]) -> (usize, usize) {
    (packets.iter().map(|packet| size_in_batch(packet)).sum(), packets.len())
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A connection to a Bedrock client
///
/// Wraps a RakNet or NetherNet connection with packet codec and Bedrock-specific handling.
pub struct Connection {
    transport: Transport,
    /// Client address, over RakNet
    address: SocketAddr,
    /// Packet codec for compression/decompression
    codec: Mutex<PacketCodec>,
    /// Enabled only after the plaintext ServerToClientHandshake packet was sent. Held until a batch is handed over to
    /// the transport, as the client can only read them in the order in which they were encrypted.
    encryption: Mutex<Option<BedrockEncryption>>,
    /// The bytes of all batches that the transport ever got
    handed_over: AtomicU64,
    /// Whether the connection is closed
    closed: AtomicBool,
    /// Whether something arrived that was encrypted
    received_encrypted: AtomicBool,
    /// Protocol version (set after negotiation)
    protocol_version: std::sync::atomic::AtomicI32,
    traffic: Traffic,
}

impl Connection {
    /// Build a live, local RakNet-backed connection for deterministic embedding tests.
    ///
    /// This is only available behind the opt-in `test-utils` feature. The normal
    /// writer, codec and lifecycle are retained; the unbound peer is never used by
    /// tests that exercise a purely downstream operation.
    #[cfg(feature = "test-utils")]
    #[doc(hidden)]
    pub async fn for_test() -> Self {
        let socket = Arc::new(
            tokio::net::UdpSocket::bind("127.0.0.1:0")
                .await
                .expect("test Connection must bind a loopback UDP socket"),
        );
        let peer: SocketAddr = "127.0.0.1:9"
            .parse()
            .expect("test peer socket address must parse");
        Self::from_rak(RakConnection::established(socket, peer, 576))
    }

    /// A NetherNet connection that the player with this key opened. There is nobody on the other end.
    #[cfg(feature = "test-utils")]
    #[doc(hidden)]
    pub fn for_nethernet_test(identity_public_key: &str) -> Self {
        let player = super::nethernet::IdentityPublicKey::from_base64(identity_public_key);
        Self::from_nethernet(NetherNetChannel::for_test(player))
    }

    /// Whether the player who opened the transport didn't log in yet.
    #[cfg(feature = "test-utils")]
    #[doc(hidden)]
    pub fn is_login_pending(&self) -> bool {
        matches!(&self.transport, Transport::NetherNet(channel) if channel.is_login_pending())
    }

    /// Pretends that the client sent something encrypted.
    #[cfg(feature = "test-utils")]
    #[doc(hidden)]
    pub fn mark_received_encrypted(&self) {
        self.received_encrypted.store(true, Ordering::Release);
    }

    /// Connects to a server over RakNet, as a client does.
    #[cfg(feature = "test-utils")]
    pub async fn connect_raknet(server: SocketAddr) -> Result<Self, ConnectionError> {
        let connection = rak_rs::Client::default().connect(server).await;
        let connection = connection.map_err(|error| ConnectionError::RakNet(error.to_string()))?;
        Ok(Self::from_rak(connection).into_server())
    }

    /// Connects to a server over NetherNet, as the player that `claims` name and `key` belongs to.
    #[cfg(feature = "test-utils")]
    pub async fn connect_nethernet(
        server: SocketAddr,
        key: &p384::ecdsa::SigningKey,
        claims: &super::nethernet::Claims,
    ) -> Result<Self, ConnectionError> {
        Ok(super::nethernet::client::connect(server, key, claims).await?.into_server())
    }

    #[cfg(feature = "test-utils")]
    fn into_server(self) -> Self {
        lock(&self.codec).expect_server_batches();
        self
    }

    /// Create a Connection from a RakNet connection
    pub(crate) fn from_rak(rak_conn: RakConnection) -> Self {
        let address = rak_conn.remote();
        Self::from_transport(Transport::RakNet(rak_conn), address)
    }

    /// Create a Connection from a NetherNet client whose data channels are open
    pub(super) fn from_nethernet(channel: NetherNetChannel) -> Self {
        let address = channel.reported().address;
        Self::from_transport(Transport::NetherNet(channel), address)
    }

    fn from_transport(transport: Transport, address: SocketAddr) -> Self {
        Self {
            transport,
            address,
            codec: Mutex::new(PacketCodec::uncompressed()),
            encryption: Mutex::new(None),
            handed_over: AtomicU64::new(0),
            closed: AtomicBool::new(false),
            received_encrypted: AtomicBool::new(false),
            protocol_version: std::sync::atomic::AtomicI32::new(0),
            traffic: Traffic::default(),
        }
    }

    /// Whether a login on this connection has to negotiate Bedrock's own encryption.
    ///
    /// NetherNet has none, since DTLS encrypts the data channels already.
    ///
    /// Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetPeer.java
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetPeer.java
    pub fn uses_bedrock_encryption(&self) -> bool {
        matches!(self.transport, Transport::RakNet(_))
    }

    /// Checks that the login chain's `identityPublicKey` is the key that opened this transport,
    /// and returns why the login must be refused otherwise. Counts for one login.
    ///
    /// RakNet always agrees, because its encryption handshake proves the same thing.
    pub fn verify_transport_identity(&self, identity_public_key: &str) -> Result<(), &'static str> {
        match &self.transport {
            Transport::RakNet(_) => Ok(()),
            Transport::NetherNet(channel) => channel.verify_login_key(identity_public_key),
        }
    }

    /// Like [`Self::verify_transport_identity`], for a player that a trusted proxy vouches for. The
    /// proxy opened the transport, so there is no key of the player to compare.
    pub fn accept_forwarded_identity(&self) -> Result<(), &'static str> {
        match &self.transport {
            Transport::RakNet(_) => Ok(()),
            Transport::NetherNet(channel) => channel.accept_forwarded_identity(),
        }
    }

    /// Whether the client sent something encrypted, which proves that it knows the key.
    pub fn has_received_encrypted(&self) -> bool {
        self.received_encrypted.load(Ordering::Acquire)
    }

    /// Why the connection ended, unless this side closed it.
    pub fn disconnect_reason(&self) -> Option<DisconnectReason> {
        match &self.transport {
            Transport::RakNet(connection) => connection
                .disconnect_reason()
                .filter(|reason| !matches!(reason, DisconnectReason::Disconnected | DisconnectReason::ShuttingDown)),
            Transport::NetherNet(channel) => channel.disconnect_reason(),
        }
    }

    fn require_bedrock_encryption(&self) -> Result<(), ConnectionError> {
        if self.uses_bedrock_encryption() {
            return Ok(());
        }
        Err(ConnectionError::EncryptionError(
            "NetherNet has no Bedrock encryption".to_owned(),
        ))
    }

    /// Enable bidirectional Bedrock AES-CTR batch encryption after the handshake.
    pub fn enable_encryption(&self, key: [u8; 32]) -> Result<(), ConnectionError> {
        self.require_bedrock_encryption()?;
        if self.closed.load(Ordering::Acquire) {
            return Err(ConnectionError::Closed);
        }
        let mut encryption = lock(&self.encryption);
        if encryption.is_some() {
            return Err(ConnectionError::EncryptionError("encryption already enabled".to_owned()));
        }
        *encryption = Some(BedrockEncryption::new(key));
        debug!("Enabled Bedrock AES-CTR encryption");
        Ok(())
    }

    /// Get the client's socket address
    pub fn address(&self) -> SocketAddr {
        *self.get_socket_addr()
    }

    /// Alias for address() to match old API
    pub fn get_socket_addr(&self) -> &SocketAddr {
        match &self.transport {
            Transport::RakNet(_) => &self.address,
            // Changes when the client gets off its TURN relay
            Transport::NetherNet(channel) => &channel.reported().address,
        }
    }

    /// Where a NetherNet client signaled from, and where it counts as being.
    pub fn nethernet_addresses(&self) -> Option<(SourcedAddress, SourcedAddress)> {
        match &self.transport {
            Transport::RakNet(_) => None,
            Transport::NetherNet(channel) => Some((channel.signaled(), *channel.reported())),
        }
    }

    /// What an external signaling provider calls this join, if one sent the player.
    pub fn nethernet_ticket(&self) -> Option<&Arc<str>> {
        match &self.transport {
            Transport::RakNet(_) => None,
            Transport::NetherNet(channel) => channel.ticket(),
        }
    }

    /// How a NetherNet connection is doing.
    pub fn nethernet_stats(&self) -> Option<NetherNetStats> {
        match &self.transport {
            Transport::RakNet(_) => None,
            Transport::NetherNet(channel) => Some(channel.stats()),
        }
    }

    /// How a RakNet connection is doing.
    pub fn raknet_stats(&self) -> Option<RakNetStats> {
        match &self.transport {
            Transport::RakNet(connection) => Some(connection.statistics()),
            Transport::NetherNet(_) => None,
        }
    }

    /// The batches that went over the connection so far.
    pub fn traffic(&self) -> &Traffic {
        &self.traffic
    }

    /// How long the way to the client and back takes, or zero while that is unknown.
    ///
    /// Ported from: org/cloudburstmc/netty/channel/TransportChannel.java
    /// Link: https://github.com/CloudburstMC/Network/blob/develop/transport-common/src/main/java/org/cloudburstmc/netty/channel/TransportChannel.java
    pub fn ping(&self) -> Duration {
        match &self.transport {
            Transport::RakNet(connection) => connection.ping(),
            Transport::NetherNet(channel) => channel.stats().round_trip.unwrap_or_default(),
        }
    }

    /// Check if the connection is closed
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }

    /// Whether it is closed, and everything that came before that was read
    pub fn is_exhausted(&self) -> bool {
        if self.closed.load(Ordering::Relaxed) {
            return true;
        }
        self.transport.is_exhausted()
    }

    /// Get the negotiated protocol version
    pub fn protocol_version(&self) -> i32 {
        self.protocol_version.load(Ordering::Relaxed)
    }

    /// Set the protocol version after negotiation
    pub fn set_protocol_version(&self, version: i32) {
        self.protocol_version.store(version, Ordering::Relaxed);
    }

    /// Enable compression with the specified settings
    ///
    /// This also enables prefixed mode - after NetworkSettings negotiation,
    /// all packets must include the compression header byte prefix.
    pub fn enable_compression(&self, threshold: usize, level: u32) {
        lock(&self.codec).enable_compression(
            super::packet_codec::CompressionAlgorithm::Zlib,
            threshold,
            level,
        );
        debug!(threshold, level, "Enabled Bedrock compression");
    }

    /// Send a single packet
    pub async fn send<P: VersionedPacket>(&self, packet: &P) -> Result<(), ConnectionError> {
        self.send_batch(&[packet]).await
    }

    /// Send a batch of packets
    pub async fn send_batch<P: VersionedPacket>(
        &self,
        packets: &[&P],
    ) -> Result<(), ConnectionError> {
        if self.is_closed() {
            return Err(ConnectionError::Closed);
        }

        let version = self.protocol_version();

        // Serialize each packet
        let mut serialized_packets = Vec::with_capacity(packets.len());
        for packet in packets {
            let mut buf = BytesMut::new();

            // Write packet ID as varint
            buf.write_unsigned_var_int(P::packet_id());

            // Serialize packet data
            packet
                .serialize(&mut buf, version)
                .map_err(|e| ConnectionError::EncodeError(e.to_string()))?;

            serialized_packets.push(buf.freeze());
        }

        // Keep every outbound API on the same compress -> encrypt -> 0xFE path.
        self.send_raw_batch(&serialized_packets).await
    }

    /// Send raw packet bytes (already serialized)
    pub async fn send_raw(&self, data: Bytes) -> Result<(), ConnectionError> {
        self.send_raw_batch(&[data]).await
    }

    /// Send a batch of raw game packets as a single frame.
    ///
    /// Bedrock protocol batches multiple game packets into a single frame
    /// for efficiency. Each `data` item is a serialized game packet (varint packet ID + payload).
    pub async fn send_raw_batch(&self, packets: &[Bytes]) -> Result<(), ConnectionError> {
        let result = self.hand_over(None, contents(packets), |codec, message| codec.append_batch(packets, message));
        self.finish(result).await
    }

    /// Sends a batch whose packets have their lengths in front already. The parts are only put together by
    /// the compression, so none of them is there twice. `packets` tells how many there are, for the statistics.
    pub async fn send_framed_batch(&self, parts: Vec<Bytes>, packets: usize) -> Result<(), ConnectionError> {
        let size = parts.iter().map(Bytes::len).sum();
        // The parts are gone once they are compressed
        let result = self.hand_over(None, (size, packets), move |codec, message| codec.append_framed(&parts, message));
        self.finish(result).await
    }

    /// Writes the final plaintext handshake and enables encryption without permitting an
    /// interleaving outbound frame. Callers must use this transition instead of send+enable.
    pub async fn send_raw_and_enable_encryption(
        &self,
        packet: Bytes,
        key: [u8; 32],
    ) -> Result<(), ConnectionError> {
        self.require_bedrock_encryption()?;
        let result = self.hand_over(Some(key), contents(std::slice::from_ref(&packet)), |codec, message| codec.append_batch(&[packet], message));
        self.finish(result).await
    }

    /// Closes the connection if a batch is missing, as the client could read nothing that follows. Then the others get
    /// their turn: nothing else in sending waits, so many batches in a row would keep the thread from them.
    async fn finish(&self, result: Result<(), ConnectionError>) -> Result<(), ConnectionError> {
        // These two come before the batch is encrypted
        if !matches!(result, Ok(()) | Err(ConnectionError::CompressionError(_) | ConnectionError::EncryptionError(_))) {
            self.close().await;
        }
        tokio::task::yield_now().await;
        result
    }

    /// Hands the batch that `append` writes to the transport, and encrypts everything after it if there is a key.
    /// The sizes are for the statistics. There is no point to wait at, so nobody who gives up on sending can leave a batch half sent.
    fn hand_over(
        &self,
        next_key: Option<[u8; 32]>,
        (size, packets): (usize, usize),
        append: impl FnOnce(&PacketCodec, &mut Vec<u8>) -> std::io::Result<()>,
    ) -> Result<(), ConnectionError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(ConnectionError::Closed);
        }
        // Everything is written into this one buffer, which the transport sends from
        let mut message = Vec::from_iter(self.transport.frame_id());
        let start = message.len();
        let codec = *lock(&self.codec);
        append(&codec, &mut message).map_err(|error| ConnectionError::CompressionError(error.to_string()))?;
        // It can wait there for long, so it takes no more memory than it needs
        message.shrink_to(message.len() + CHECKSUM_SIZE);

        let mut encryption = lock(&self.encryption);
        match encryption.as_mut() {
            Some(_) if next_key.is_some() => {
                return Err(ConnectionError::EncryptionError("encryption already enabled".to_owned()));
            }
            Some(encryption) => encryption.encrypt(&mut message, start),
            None => {}
        }
        let bytes = message.len();
        self.handed_over.fetch_add(bytes as u64, Ordering::Relaxed);
        self.transport.send(message.into())?;
        self.traffic.sent.add(bytes, size, packets);
        if let Some(key) = next_key {
            *encryption = Some(BedrockEncryption::new(key));
        }
        Ok(())
    }

    /// How many bytes the transport ever got. What it doesn't have anymore, the peer has confirmed.
    pub fn handed_over_bytes(&self) -> u64 {
        self.handed_over.load(Ordering::Relaxed)
    }

    /// How many bytes the transport still has to send
    pub fn unsent_bytes(&self) -> usize {
        match &self.transport {
            Transport::RakNet(connection) => connection.unsent_bytes(),
            Transport::NetherNet(channel) => channel.unsent_bytes(),
        }
    }

    /// How many bytes the transport keeps because the peer didn't confirm them yet
    pub fn unacknowledged_bytes(&self) -> usize {
        match &self.transport {
            Transport::RakNet(connection) => connection.unacknowledged_bytes(),
            Transport::NetherNet(channel) => channel.unacknowledged_bytes(),
        }
    }

    /// How many bytes of the peer nobody has read yet
    pub fn unread_bytes(&self) -> usize {
        match &self.transport {
            Transport::RakNet(connection) => connection.unread_bytes(),
            Transport::NetherNet(channel) => channel.unread_bytes(),
        }
    }

    /// How many bytes the packets of one batch may have with their lengths, before compression. A batch is one message
    /// of the transport, and compression and encryption can make it a little larger. A single packet may still be
    /// larger, as it has to go somewhere.
    ///
    /// Ported from: `BedrockBatchEncoder.maxBatchSize`
    pub fn max_batch_size(&self) -> usize {
        let max = self.transport.max_message_size();
        max - max / 64
    }

    /// Receive raw packet bytes
    ///
    /// Returns a vector of raw packet bytes (packet ID + data).
    /// Use this when you need to handle packets dynamically.
    ///
    /// This loops internally to skip empty messages until it receives a game packet
    /// (0xFE wrapper) or the connection closes.
    ///
    /// Sends can go on while this waits.
    pub async fn recv_raw(&self) -> Result<Vec<Bytes>, ConnectionError> {
        let batch = self.recv_batch().await?;
        self.decode_raw(batch)
    }

    /// The next batch as it arrived, but decrypted. [`Self::decode`] reads the packets in it, which can need much
    /// more memory.
    pub async fn recv_batch(&self) -> Result<Bytes, ConnectionError> {
        // Loop to skip non-game packets
        let max_retries = 100; // Prevent infinite loop
        for _ in 0..max_retries {
            if self.is_closed() {
                return Err(ConnectionError::Closed);
            }

            let Some(mut data) = self.transport.recv().await else {
                self.closed.store(true, Ordering::Relaxed);
                return Err(ConnectionError::Closed);
            };

            if data.is_empty() {
                // Empty data, try again
                continue;
            }

            self.traffic.received.add(data.len(), 0, 0);
            // Check for game packet wrapper (0xFE)
            if let Some(frame_id) = self.transport.frame_id() {
                if data[0] != frame_id {
                    return Err(ConnectionError::InvalidPacket(format!("Invalid frame ID: {}", data[0])));
                }
                data.advance(1);
            }

            // Got a game packet! Decode the batch
            debug!(batch_len = data.len(), "Received Bedrock game packet");
            let batch = match lock(&self.encryption).as_mut() {
                Some(encryption) => {
                    let batch = encryption.decrypt(data)?;
                    self.received_encrypted.store(true, Ordering::Release);
                    batch
                }
                None => data,
            };
            return Ok(batch);
        }

        // Exhausted retries
        warn!("recv_batch: exceeded max retries waiting for game packet");
        Ok(Bytes::new())
    }

    fn decode_raw(&self, batch: Bytes) -> Result<Vec<Bytes>, ConnectionError> {
        if batch.is_empty() {
            return Ok(Vec::new());
        }
        let codec = *lock(&self.codec);
        let packets = codec
            .decode_batch(batch)
            .map_err(|e| ConnectionError::CompressionError(e.to_string()))?;
        let (size, count) = contents(&packets);
        self.traffic.received.add(0, size, count);

        trace!(
            packet_count = packets.len(),
            "Received Bedrock game packet batch"
        );
        Ok(packets)
    }

    /// Receive and deserialize packets
    ///
    /// Returns packet ID and raw bytes for each packet in the batch.
    /// The caller is responsible for deserializing based on packet ID.
    ///
    /// The header also says which player of a split screen sent it, and to which one. Only the first one is known here,
    /// so packets to the others are dropped.
    pub async fn recv(&self) -> Result<Vec<(u32, Bytes)>, ConnectionError> {
        let batch = self.recv_batch().await?;
        self.decode(batch)
    }

    /// The packets in a batch of [`Self::recv_batch`], as [`Self::recv`] returns them
    pub fn decode(&self, batch: Bytes) -> Result<Vec<(u32, Bytes)>, ConnectionError> {
        let raw_packets = self.decode_raw(batch)?;

        let mut result = Vec::with_capacity(raw_packets.len());
        for mut packet in raw_packets {
            if packet.is_empty() {
                continue;
            }

            // Ported from: org/cloudburstmc/protocol/bedrock/netty/codec/packet/BedrockPacketCodec_v3.java
            let header = packet
                .read_unsigned_var_int()
                .map_err(|e| ConnectionError::DecodeError(e.to_string()))?;
            let target = header >> 12 & 3;
            if target == 0 {
                result.push((header & 0x3ff, packet));
            }
        }

        Ok(result)
    }

    /// Throws away what still arrives until the connection is closed, without even decoding it
    ///
    /// Ported from: `BedrockPeer.blackholeInboundPackets`
    pub async fn discard(&self) {
        while self.transport.recv().await.is_some() {}
        self.closed.store(true, Ordering::Relaxed);
    }

    /// Close the connection
    pub async fn close(&self) {
        // Also if the client left on its own
        super::shared_blocks::forget_old();
        if self.closed.swap(true, Ordering::Relaxed) {
            return; // Already closed
        }

        debug!("Closing Bedrock connection");
        self.transport.close().await;
    }

    /// Close the connection with a disconnect reason
    pub async fn disconnect(&self, reason: &str) {
        use crate::packet::{DisconnectFailReason, DisconnectPacket};

        // Send disconnect packet before closing
        let disconnect = DisconnectPacket {
            reason: DisconnectFailReason::Kicked,
            message_skipped: false,
            kick_message: reason.to_string(),
            filtered_message: String::new(),
        };

        if let Err(e) = self.send(&disconnect).await {
            debug!("Failed to send disconnect packet: {:?}", e);
        }

        self.close().await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::super::traffic::Moved;
    use super::*;
    use crate::packet::{DisconnectPacket, ServerToClientHandshakePacket};

    const KEY: [u8; 32] = [0x42; 32];

    /// A connection, and the RakNet client at its other end.
    async fn connected() -> (Arc<Connection>, RakConnection) {
        struct Quiet;
        impl rak_rs::ServerHandler for Quiet {
            fn ping(&self, _: u64, _: SocketAddr) -> String {
                String::new()
            }
        }
        let mut listener =
            rak_rs::Listener::bind("127.0.0.1:0".parse().unwrap(), Default::default(), Quiet).await.unwrap();
        let client = rak_rs::Client::default().connect(listener.address()).await.unwrap();
        let server = listener.accept().await.unwrap();
        // Dropping the listener would end the connection
        tokio::spawn(async move { while listener.accept().await.is_some() {} });
        (Arc::new(Connection::from_rak(server)), client)
    }

    /// The packets of the next batch that the client gets.
    async fn next_batch(client: &RakConnection, encryption: Option<&mut BedrockEncryption>) -> Vec<Bytes> {
        let mut message = client.recv().await.unwrap();
        assert_eq!(message.get_u8(), 0xFE);
        let batch = match encryption {
            Some(encryption) => encryption.decrypt(message).unwrap(),
            None => message,
        };
        PacketCodec::uncompressed().decode_batch(batch).unwrap()
    }

    /// The client can only read what arrives in the order in which it was encrypted.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn batches_of_several_tasks_stay_readable() {
        const TASKS: usize = 8;
        const BATCHES: usize = 100;
        let (connection, client) = connected().await;
        connection.enable_encryption(KEY).unwrap();
        for task in 0..TASKS {
            let connection = connection.clone();
            tokio::spawn(async move {
                for batch in 0..BATCHES {
                    // They take differently long to encrypt
                    let packet = vec![task as u8; 1 + batch * task * 7];
                    connection.send_raw_batch(&[vec![batch as u8].into(), packet.into()]).await.unwrap();
                    tokio::task::yield_now().await;
                }
            });
        }
        let mut encryption = BedrockEncryption::new(KEY);
        let mut next = [0; TASKS];
        for _ in 0..TASKS * BATCHES {
            let packets = next_batch(&client, Some(&mut encryption)).await;
            let [number, packet] = &packets[..] else { panic!("{packets:?}") };
            let task = usize::from(packet[0]);
            assert_eq!(usize::from(number[0]), next[task], "task {task}");
            assert_eq!(packet.len(), 1 + next[task] * task * 7);
            next[task] += 1;
        }
        assert_eq!(next, [BATCHES; TASKS]);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn everything_after_the_handshake_is_encrypted() {
        for _ in 0..20 {
            let (connection, client) = connected().await;
            let other = connection.clone();
            let others = tokio::spawn(async move {
                for number in 0..50 {
                    other.send_raw(vec![2, number].into()).await.unwrap();
                }
            });
            connection.send_raw_and_enable_encryption(Bytes::from_static(b"\x03handshake"), KEY).await.unwrap();
            others.await.unwrap();

            let mut encryption = None;
            let mut number = 0;
            while number < 50 || encryption.is_none() {
                let packets = next_batch(&client, encryption.as_mut()).await;
                match &packets[..] {
                    [packet] if packet[0] == 3 => encryption = Some(BedrockEncryption::new(KEY)),
                    [packet] => {
                        assert_eq!(packet[..], [2, number]);
                        number += 1;
                    }
                    packets => panic!("{packets:?}"),
                }
            }
        }
    }

    #[tokio::test]
    async fn encryption_is_enabled_only_once() {
        let (connection, client) = connected().await;
        let handshake = Bytes::from_static(b"\x03handshake");
        connection.send_raw_and_enable_encryption(handshake.clone(), KEY).await.unwrap();
        for result in [
            connection.send_raw_and_enable_encryption(handshake.clone(), KEY).await,
            connection.enable_encryption(KEY),
        ] {
            assert!(matches!(result, Err(ConnectionError::EncryptionError(_))));
        }
        // Nothing of the second one was sent or counted, and the connection goes on
        connection.send_raw(Bytes::from_static(b"\x32next")).await.unwrap();
        assert_eq!(next_batch(&client, None).await, [handshake]);
        let next = next_batch(&client, Some(&mut BedrockEncryption::new(KEY))).await;
        assert_eq!(next, [Bytes::from_static(b"\x32next")]);
    }

    #[tokio::test]
    async fn a_batch_that_cannot_be_sent_ends_the_connection() {
        let (connection, client) = connected().await;
        connection.enable_encryption(KEY).unwrap();
        let too_large = Bytes::from(vec![5; connection.transport.max_message_size()]);
        assert!(matches!(connection.send_raw(too_large).await, Err(ConnectionError::RakNet(_))));
        assert!(connection.is_closed());
        assert!(matches!(connection.send_raw(Bytes::from_static(b"\x32")).await, Err(ConnectionError::Closed)));
        assert_eq!(client.recv().await, None);
    }

    #[tokio::test]
    async fn many_batches_in_a_row_let_others_go_on() {
        let (connection, _client) = connected().await;
        let turns = Arc::new(AtomicUsize::new(0));
        let counter = turns.clone();
        let others = tokio::spawn(async move {
            loop {
                counter.fetch_add(1, Ordering::Relaxed);
                tokio::task::yield_now().await;
            }
        });
        for _ in 0..50 {
            connection.send_raw(Bytes::from_static(b"\x32")).await.unwrap();
        }
        assert!(turns.load(Ordering::Relaxed) >= 40);
        others.abort();
    }

    #[tokio::test]
    async fn all_ways_to_send_are_encrypted_and_compressed() {
        let (connection, client) = connected().await;
        connection.set_protocol_version(924);
        connection.send(&ServerToClientHandshakePacket::new("plain")).await.unwrap();
        assert_eq!(next_batch(&client, None).await[0][0], ServerToClientHandshakePacket::packet_id() as u8);

        connection.enable_encryption(KEY).unwrap();
        connection.enable_compression(100, 6);
        let small = [Bytes::from_static(b"\x12one"), Bytes::from_static(b"\x13two")];
        let large = [Bytes::from(vec![7; 100_000])];
        connection.send_raw(small[0].clone()).await.unwrap();
        connection.send_raw_batch(&small).await.unwrap();
        // A part can end in the middle of a packet
        let framed = [&b"\x04\x12one\x04"[..], b"\x13two"].map(Bytes::from_static);
        connection.send_framed_batch(framed.to_vec(), 2).await.unwrap();
        connection.send_raw_batch(&large).await.unwrap();
        connection.disconnect("bye").await;

        let mut encryption = BedrockEncryption::new(KEY);
        for (header, expected) in [(0xff, &small[..1]), (0xff, &small[..]), (0xff, &small[..]), (0, &large[..])] {
            let message = client.recv().await.unwrap();
            let batch = encryption.decrypt(message.slice(1..)).unwrap();
            assert_eq!(batch[0], header);
            assert!(batch.len() < 1000);
            assert_eq!(PacketCodec::new().decode_batch(batch).unwrap(), expected);
        }
        let last = encryption.decrypt(client.recv().await.unwrap().slice(1..)).unwrap();
        let packets = PacketCodec::new().decode_batch(last).unwrap();
        assert_eq!(packets[0][0], DisconnectPacket::packet_id() as u8);
        assert!(connection.is_closed());
    }

    #[tokio::test]
    async fn counts_what_it_sends_and_receives() {
        let (connection, client) = connected().await;
        connection.enable_compression(100, 6);
        let packets = [Bytes::from_static(b"\x12one"), vec![7; 1000].into()];
        connection.send_raw_batch(&packets).await.unwrap();
        connection.send_framed_batch(vec![Bytes::from_static(b"\x04\x12one")], 1).await.unwrap();
        let messages = [client.recv().await.unwrap(), client.recv().await.unwrap()];
        let bytes = messages.iter().map(|message| message.len() as u64).sum();
        // With the lengths, which are 1 and 2 bytes
        let sent = Moved { bytes, uncompressed: 5 + 1002 + 5, packets: 3 };
        assert_eq!(connection.traffic().sent.read(), sent);
        assert_eq!(connection.traffic().received.read(), Moved::default());

        // The client sends the same back
        for message in messages {
            client.send(message, Reliability::ReliableOrdered).unwrap();
            connection.recv().await.unwrap();
        }
        assert_eq!(connection.traffic().received.read(), sent);
        let network = connection.raknet_stats().unwrap();
        assert!(network.bytes_sent > bytes && network.bytes_received > bytes, "{network:?}");
        assert!(network.datagrams_sent >= 2 && network.datagrams_received >= 2, "{network:?}");
    }
}
