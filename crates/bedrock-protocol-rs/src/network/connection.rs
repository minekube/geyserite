//! Individual Bedrock client connection

use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bytes::{Buf, Bytes, BytesMut};
use rak_rs::{Connection as RakConnection, DisconnectReason, Reliability};
use tokio::sync::{mpsc, oneshot, Mutex};
use tracing::{debug, trace, warn};

use super::encryption::BedrockEncryption;
use super::error::ConnectionError;
use super::nethernet::{NetherNetChannel, NetherNetStats, SourcedAddress};
use super::packet_codec::PacketCodec;
use crate::packet::VersionedPacket;
use crate::types::{VarIntRead, VarIntWrite};

/// The narrow boundary between Bedrock batch encoding and the transport's reliable enqueue.
///
/// Keeping this boundary explicit is important: AES-CTR advances when the frame is built,
/// so the same critical section must also own the enqueue that establishes peer ordering.
/// The production implementation is deliberately just the thin [`Transport`]; tests use a
/// recording implementation to force interleavings without replacing Connection behaviour.
trait OutboundFrameSink: Send + Sync {
    fn enqueue<'a>(
        &'a self,
        frame: Bytes,
    ) -> Pin<Box<dyn Future<Output = Result<(), ConnectionError>> + Send + 'a>>;
}

/// A deliberately bounded queue: it bounds retained encoded packet input as well as the
/// number of callers that can be waiting behind a slow peer.  The writer is the sole
/// owner of the stateful AES-CTR send half, which makes packet order independent of caller
/// cancellation.
const OUTBOUND_QUEUE_CAPACITY: usize = 64;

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

struct OutboundWriterState {
    transport: Arc<Transport>,
    codec: Arc<Mutex<PacketCodec>>,
    encryption: Arc<Mutex<Option<BedrockEncryption>>>,
    sink: Arc<dyn OutboundFrameSink>,
    closed: Arc<AtomicBool>,
}

/// The packets of one batch
enum Packets {
    /// One by one, without their lengths
    Single(Vec<Bytes>),
    /// Everything that is in the batch, in parts that can begin and end anywhere
    Framed(Vec<Bytes>),
}

enum OutboundRequest {
    Batch {
        packets: Packets,
        enable_encryption_after_send: Option<[u8; 32]>,
        completed: oneshot::Sender<Result<(), ConnectionError>>,
    },
    EnableEncryption {
        key: [u8; 32],
        completed: oneshot::Sender<Result<(), ConnectionError>>,
    },
}

async fn terminally_close_outbound(state: &OutboundWriterState) {
    if !state.closed.swap(true, Ordering::AcqRel) {
        state.transport.close().await;
    }
}

async fn run_outbound_writer(
    mut receiver: mpsc::Receiver<OutboundRequest>,
    state: OutboundWriterState,
) {
    while let Some(request) = receiver.recv().await {
        let result = match request {
            OutboundRequest::EnableEncryption { key, completed } => {
                let result = if state.closed.load(Ordering::Acquire) {
                    Err(ConnectionError::Closed)
                } else {
                    let mut encryption = state.encryption.lock().await;
                    if encryption.is_some() {
                        Err(ConnectionError::EncryptionError(
                            "encryption already enabled".to_owned(),
                        ))
                    } else {
                        *encryption = Some(BedrockEncryption::new(key));
                        debug!("Enabled Bedrock AES-CTR encryption");
                        Ok(())
                    }
                };
                let _ = completed.send(result);
                continue;
            }
            OutboundRequest::Batch {
                packets,
                enable_encryption_after_send,
                completed,
            } => (packets, enable_encryption_after_send, completed),
        };

        let (packets, enable_encryption_after_send, completed) = result;
        let send_result = if state.closed.load(Ordering::Acquire) {
            Err(ConnectionError::Closed)
        } else {
            // Check before serializing a byte. A duplicate transition is a zero-write and
            // zero-counter-advance error even when requests were queued concurrently.
            let duplicate =
                enable_encryption_after_send.is_some() && state.encryption.lock().await.is_some();
            if duplicate {
                Err(ConnectionError::EncryptionError(
                    "encryption already enabled".to_owned(),
                ))
            } else {
                let encoded = {
                    let codec = state.codec.lock().await;
                    match &packets {
                        Packets::Single(packets) => codec.encode_batch(packets),
                        Packets::Framed(parts) => codec.encode_framed(parts),
                    }
                };
                drop(packets);
                match encoded {
                    Ok(encoded) => {
                        let encoded = {
                            let mut encryption = state.encryption.lock().await;
                            match encryption.as_mut() {
                                Some(encryption) => encryption.encrypt(encoded),
                                None => encoded,
                            }
                        };
                        let frame = match state.transport.frame_id() {
                            Some(id) => {
                                let mut frame = BytesMut::with_capacity(1 + encoded.len());
                                frame.extend_from_slice(&[id]);
                                frame.extend_from_slice(&encoded);
                                frame.freeze()
                            }
                            None => encoded,
                        };
                        match state.sink.enqueue(frame).await {
                            Ok(()) => {
                                if let Some(key) = enable_encryption_after_send {
                                    let mut encryption = state.encryption.lock().await;
                                    debug_assert!(encryption.is_none());
                                    *encryption = Some(BedrockEncryption::new(key));
                                }
                                Ok(())
                            }
                            Err(error) => {
                                // CTR was advanced before the final enqueue boundary. No
                                // outbound-sink error is recoverable, regardless of the
                                // concrete error variant supplied by a future adapter.
                                terminally_close_outbound(&state).await;
                                Err(error)
                            }
                        }
                    }
                    Err(error) => Err(ConnectionError::CompressionError(error.to_string())),
                }
            }
        };

        // Validation and encoding errors are pre-CTR and leave the connection usable; an
        // enqueue error is closed at the exact boundary above.
        let _ = completed.send(send_result);
    }
}

impl OutboundFrameSink for Transport {
    fn enqueue<'a>(
        &'a self,
        frame: Bytes,
    ) -> Pin<Box<dyn Future<Output = Result<(), ConnectionError>> + Send + 'a>> {
        Box::pin(async move {
            match self {
                Self::RakNet(connection) => Ok(connection.send(frame, Reliability::ReliableOrdered)?),
                Self::NetherNet(channel) => channel.send(frame),
            }
        })
    }
}

/// A connection to a Bedrock client
///
/// Wraps a RakNet or NetherNet connection with packet codec and Bedrock-specific handling.
pub struct Connection {
    transport: Arc<Transport>,
    /// Client address, over RakNet
    address: SocketAddr,
    /// Packet codec for compression/decompression
    codec: Arc<Mutex<PacketCodec>>,
    /// Enabled only after the plaintext ServerToClientHandshake packet was sent.
    encryption: Arc<Mutex<Option<BedrockEncryption>>>,
    /// Bounded command queue for the single per-connection outbound writer.
    /// Requests only enter it before any compression or CTR state is mutated.
    outbound_sender: mpsc::Sender<OutboundRequest>,
    /// Whether the connection is closed
    closed: Arc<AtomicBool>,
    /// Whether something arrived that was encrypted
    received_encrypted: AtomicBool,
    /// Protocol version (set after negotiation)
    protocol_version: std::sync::atomic::AtomicI32,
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
        matches!(&*self.transport, Transport::NetherNet(channel) if channel.is_login_pending())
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
        Ok(Self::from_rak(connection).to_server().await)
    }

    /// Connects to a server over NetherNet, as the player that `claims` name and `key` belongs to.
    #[cfg(feature = "test-utils")]
    pub async fn connect_nethernet(
        server: SocketAddr,
        key: &p384::ecdsa::SigningKey,
        claims: &super::nethernet::Claims,
    ) -> Result<Self, ConnectionError> {
        Ok(super::nethernet::client::connect(server, key, claims).await?.to_server().await)
    }

    #[cfg(feature = "test-utils")]
    async fn to_server(self) -> Self {
        self.codec.lock().await.expect_server_batches();
        self
    }

    /// Create a Connection from a RakNet connection
    pub(crate) fn from_rak(rak_conn: RakConnection) -> Self {
        let address = rak_conn.remote();
        Self::from_transport(Arc::new(Transport::RakNet(rak_conn)), address, None)
    }

    /// Create a Connection from a NetherNet client whose data channels are open
    pub(super) fn from_nethernet(channel: NetherNetChannel) -> Self {
        let address = channel.reported().address;
        Self::from_transport(Arc::new(Transport::NetherNet(channel)), address, None)
    }

    fn from_transport(
        transport: Arc<Transport>,
        address: SocketAddr,
        outbound_sink: Option<Arc<dyn OutboundFrameSink>>,
    ) -> Self {
        let outbound_sink = outbound_sink.unwrap_or_else(|| transport.clone());
        let codec = Arc::new(Mutex::new(PacketCodec::uncompressed()));
        let encryption = Arc::new(Mutex::new(None));
        let closed = Arc::new(AtomicBool::new(false));
        let (outbound_sender, outbound_receiver) = mpsc::channel(OUTBOUND_QUEUE_CAPACITY);
        tokio::spawn(run_outbound_writer(
            outbound_receiver,
            OutboundWriterState {
                transport: transport.clone(),
                codec: codec.clone(),
                encryption: encryption.clone(),
                sink: outbound_sink,
                closed: closed.clone(),
            },
        ));

        Self {
            transport,
            address,
            codec,
            encryption,
            outbound_sender,
            closed,
            received_encrypted: AtomicBool::new(false),
            protocol_version: std::sync::atomic::AtomicI32::new(0),
        }
    }

    /// Whether a login on this connection has to negotiate Bedrock's own encryption.
    ///
    /// NetherNet has none, since DTLS encrypts the data channels already.
    ///
    /// Ported from: org/geysermc/geyser/network/bedrock/nethernet/NetherNetPeer.java
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/bedrock/nethernet/NetherNetPeer.java
    pub fn uses_bedrock_encryption(&self) -> bool {
        matches!(*self.transport, Transport::RakNet(_))
    }

    /// Checks that the login chain's `identityPublicKey` is the key that opened this transport,
    /// and returns why the login must be refused otherwise. Counts for one login.
    ///
    /// RakNet always agrees, because its encryption handshake proves the same thing.
    pub fn verify_transport_identity(&self, identity_public_key: &str) -> Result<(), &'static str> {
        match &*self.transport {
            Transport::RakNet(_) => Ok(()),
            Transport::NetherNet(channel) => channel.verify_login_key(identity_public_key),
        }
    }

    /// Like [`Self::verify_transport_identity`], for a player that a trusted proxy vouches for. The
    /// proxy opened the transport, so there is no key of the player to compare.
    pub fn accept_forwarded_identity(&self) -> Result<(), &'static str> {
        match &*self.transport {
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
        match &*self.transport {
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
    pub async fn enable_encryption(&self, key: [u8; 32]) -> Result<(), ConnectionError> {
        self.require_bedrock_encryption()?;
        let (completed, receiver) = oneshot::channel();
        self.submit(
            OutboundRequest::EnableEncryption { key, completed },
            receiver,
        )
        .await
    }

    /// Get the client's socket address
    pub fn address(&self) -> SocketAddr {
        *self.get_socket_addr()
    }

    /// Alias for address() to match old API
    pub fn get_socket_addr(&self) -> &SocketAddr {
        match &*self.transport {
            Transport::RakNet(_) => &self.address,
            // Changes when the client gets off its TURN relay
            Transport::NetherNet(channel) => &channel.reported().address,
        }
    }

    /// Where a NetherNet client signaled from, and where it counts as being.
    pub fn nethernet_addresses(&self) -> Option<(SourcedAddress, SourcedAddress)> {
        match &*self.transport {
            Transport::RakNet(_) => None,
            Transport::NetherNet(channel) => Some((channel.signaled(), *channel.reported())),
        }
    }

    /// What an external signaling provider calls this join, if one sent the player.
    pub fn nethernet_ticket(&self) -> Option<&Arc<str>> {
        match &*self.transport {
            Transport::RakNet(_) => None,
            Transport::NetherNet(channel) => channel.ticket(),
        }
    }

    /// How a NetherNet connection is doing.
    pub fn nethernet_stats(&self) -> Option<NetherNetStats> {
        match &*self.transport {
            Transport::RakNet(_) => None,
            Transport::NetherNet(channel) => Some(channel.stats()),
        }
    }

    /// How long the way to the client and back takes, or zero while that is unknown.
    ///
    /// Ported from: org/cloudburstmc/netty/channel/TransportChannel.java
    /// Link: https://github.com/CloudburstMC/Network/blob/develop/transport-common/src/main/java/org/cloudburstmc/netty/channel/TransportChannel.java
    pub fn ping(&self) -> Duration {
        match &*self.transport {
            Transport::RakNet(connection) => connection.ping(),
            Transport::NetherNet(channel) => channel.stats().round_trip.unwrap_or_default(),
        }
    }

    /// Check if the connection is closed
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Relaxed)
    }

    /// Check if the connection is closed (async version for compatibility)
    pub async fn is_closed_async(&self) -> bool {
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
    pub async fn enable_compression(&self, threshold: usize, level: u32) {
        let mut codec = self.codec.lock().await;
        codec.enable_compression(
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
        if self.is_closed() {
            return Err(ConnectionError::Closed);
        }

        self.submit_raw_batch(Packets::Single(packets.to_vec()), None).await
    }

    /// Sends a batch whose packets have their lengths in front already. The parts are only put together by
    /// the compression, so none of them is there twice.
    pub async fn send_framed_batch(&self, parts: Vec<Bytes>) -> Result<(), ConnectionError> {
        if self.is_closed() {
            return Err(ConnectionError::Closed);
        }

        self.submit_raw_batch(Packets::Framed(parts), None).await
    }

    /// Writes the final plaintext handshake and enables encryption without permitting an
    /// interleaving outbound frame. Callers must use this transition instead of send+enable.
    pub async fn send_raw_and_enable_encryption(
        &self,
        packet: Bytes,
        key: [u8; 32],
    ) -> Result<(), ConnectionError> {
        self.require_bedrock_encryption()?;
        self.submit_raw_batch(Packets::Single(vec![packet]), Some(key)).await
    }

    /// Submit work to the long-lived connection-owned writer. Once this bounded queue accepts
    /// a request it completes independently of the caller's future, so cancellation cannot
    /// release an AES-CTR segment midway through its corresponding enqueue.
    async fn submit_raw_batch(
        &self,
        packets: Packets,
        enable_encryption_after_send: Option<[u8; 32]>,
    ) -> Result<(), ConnectionError> {
        let (completed, receiver) = oneshot::channel();
        self.submit(
            OutboundRequest::Batch {
                packets,
                enable_encryption_after_send,
                completed,
            },
            receiver,
        )
        .await
    }

    async fn submit(
        &self,
        request: OutboundRequest,
        receiver: oneshot::Receiver<Result<(), ConnectionError>>,
    ) -> Result<(), ConnectionError> {
        if self.closed.load(Ordering::Acquire) {
            return Err(ConnectionError::Closed);
        }
        // Awaiting capacity is deliberately before encode/encrypt. Cancelling here drops the
        // request with no emitted frame and no CTR advancement; after acceptance the writer
        // owns the operation even if this caller drops its acknowledgement receiver.
        self.outbound_sender
            .send(request)
            .await
            .map_err(|_| ConnectionError::Closed)?;
        receiver.await.unwrap_or(Err(ConnectionError::Closed))
    }

    /// How many bytes the transport still has to send
    pub fn unsent_bytes(&self) -> usize {
        match &*self.transport {
            Transport::RakNet(connection) => connection.unsent_bytes(),
            Transport::NetherNet(channel) => channel.unsent_bytes(),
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
        // Loop to skip non-game packets
        let max_retries = 100; // Prevent infinite loop
        for _ in 0..max_retries {
            if self.is_closed() {
                return Err(ConnectionError::Closed);
            }

            let mut data = match self.transport.recv().await {
                Some(data) => data,
                None => {
                    // Channel closed
                    self.closed.store(true, Ordering::Relaxed);
                    return Err(ConnectionError::Closed);
                }
            };

            if data.is_empty() {
                // Empty data, try again
                continue;
            }

            // Check for game packet wrapper (0xFE)
            if let Some(frame_id) = self.transport.frame_id() {
                if data[0] != frame_id {
                    return Err(ConnectionError::InvalidPacket(format!("Invalid frame ID: {}", data[0])));
                }
                data.advance(1);
            }

            // Got a game packet! Decode the batch
            debug!(batch_len = data.len(), "Received Bedrock game packet");
            let batch = {
                let mut encryption = self.encryption.lock().await;
                match encryption.as_mut() {
                    Some(encryption) => {
                        let batch = encryption.decrypt(data)?;
                        self.received_encrypted.store(true, Ordering::Release);
                        batch
                    }
                    None => data,
                }
            };
            let codec = self.codec.lock().await;
            let packets = codec
                .decode_batch(batch)
                .map_err(|e| ConnectionError::CompressionError(e.to_string()))?;

            trace!(
                packet_count = packets.len(),
                "Received Bedrock game packet batch"
            );
            return Ok(packets);
        }

        // Exhausted retries
        warn!("recv_raw: exceeded max retries waiting for game packet");
        Ok(vec![])
    }

    /// Receive and deserialize packets
    ///
    /// Returns packet ID and raw bytes for each packet in the batch.
    /// The caller is responsible for deserializing based on packet ID.
    ///
    /// The header also says which player of a split screen sent it, and to which one. Only the first one is known here,
    /// so packets to the others are dropped.
    pub async fn recv(&self) -> Result<Vec<(u32, Bytes)>, ConnectionError> {
        let raw_packets = self.recv_raw().await?;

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
    use super::*;
    use crate::packet::{DisconnectPacket, ServerToClientHandshakePacket, VersionedPacket};
    use std::sync::Arc;
    use tokio::sync::oneshot;
    use tokio::time::{timeout, Duration};

    /// A permit-controlled implementation of the exact production RakNet enqueue boundary.
    /// It lets tests stop the first enqueue *after* CTR has been applied and prove that a
    /// concurrent caller cannot allocate a later CTR segment or overtake that frame.
    struct RecordingOutbound {
        frames: Mutex<Vec<Bytes>>,
        first_enqueue: Mutex<Option<(oneshot::Sender<()>, oneshot::Receiver<()>)>>,
        fail_enqueue: AtomicBool,
    }

    impl RecordingOutbound {
        fn immediate() -> Arc<Self> {
            Arc::new(Self {
                frames: Mutex::new(Vec::new()),
                first_enqueue: Mutex::new(None),
                fail_enqueue: AtomicBool::new(false),
            })
        }

        fn gated() -> (Arc<Self>, oneshot::Receiver<()>, oneshot::Sender<()>) {
            let (entered_tx, entered_rx) = oneshot::channel();
            let (permit_tx, permit_rx) = oneshot::channel();
            (
                Arc::new(Self {
                    frames: Mutex::new(Vec::new()),
                    first_enqueue: Mutex::new(Some((entered_tx, permit_rx))),
                    fail_enqueue: AtomicBool::new(false),
                }),
                entered_rx,
                permit_tx,
            )
        }

        async fn frames(&self) -> Vec<Bytes> {
            self.frames.lock().await.clone()
        }

        fn failing() -> Arc<Self> {
            Arc::new(Self {
                frames: Mutex::new(Vec::new()),
                first_enqueue: Mutex::new(None),
                fail_enqueue: AtomicBool::new(true),
            })
        }
    }

    impl OutboundFrameSink for RecordingOutbound {
        fn enqueue<'a>(
            &'a self,
            frame: Bytes,
        ) -> Pin<Box<dyn Future<Output = Result<(), ConnectionError>> + Send + 'a>> {
            Box::pin(async move {
                if let Some((entered, permit)) = self.first_enqueue.lock().await.take() {
                    let _ = entered.send(());
                    // A dropped permit is a test failure, but must not leave a spawned send
                    // permanently blocked while Tokio unwinds the assertion.
                    let _ = permit.await;
                }
                if self.fail_enqueue.load(Ordering::Acquire) {
                    return Err(ConnectionError::RakNet("test enqueue failure".to_owned()));
                }
                self.frames.lock().await.push(frame);
                Ok(())
            })
        }
    }

    /// Builds a real Connection and replaces only the final RakNet enqueue adapter. The
    /// Rak connection is intentionally live (with its normal task/lifecycle state); no packet
    /// serialization, encryption, locks, or Connection methods are mocked.
    async fn test_connection(sink: Arc<dyn OutboundFrameSink>) -> Connection {
        let socket = Arc::new(tokio::net::UdpSocket::bind("127.0.0.1:0").await.unwrap());
        let peer: SocketAddr = "127.0.0.1:9".parse().unwrap();
        let transport = Transport::RakNet(RakConnection::established(socket, peer, 576));
        Connection::from_transport(Arc::new(transport), peer, Some(sink))
    }

    fn decode_frame(frame: &Bytes, decryptor: Option<&mut BedrockEncryption>) -> Vec<Bytes> {
        assert_eq!(
            frame[0], 0xFE,
            "Bedrock batches retain the RakNet game wrapper"
        );
        let batch = Bytes::copy_from_slice(&frame[1..]);
        let batch = match decryptor {
            Some(decryptor) => decryptor.decrypt(batch).unwrap(),
            None => batch,
        };
        PacketCodec::uncompressed().decode_batch(batch).unwrap()
    }

    #[tokio::test]
    async fn concurrent_encrypted_connection_sends_cannot_overtake_ctr_enqueue() {
        let key = [0x42; 32];
        let (sink, entered, permit) = RecordingOutbound::gated();
        let connection = Arc::new(test_connection(sink.clone()).await);
        connection.enable_encryption(key).await.unwrap();

        let first = connection.clone();
        let first_send = tokio::spawn(async move {
            first
                .send_raw(Bytes::from_static(b"\x11first"))
                .await
                .unwrap();
        });
        entered
            .await
            .expect("first frame reaches the RakNet enqueue boundary");

        let second = connection.clone();
        let second_send = tokio::spawn(async move {
            second
                .send_raw(Bytes::from_static(b"\x12second"))
                .await
                .unwrap();
        });
        tokio::task::yield_now().await;
        assert!(
            sink.frames().await.is_empty(),
            "the gated first frame is not enqueued yet"
        );

        permit.send(()).unwrap();
        first_send.await.unwrap();
        second_send.await.unwrap();

        let frames = sink.frames().await;
        assert_eq!(frames.len(), 2);
        let mut peer = BedrockEncryption::new(key);
        assert_eq!(
            decode_frame(&frames[0], Some(&mut peer)),
            vec![Bytes::from_static(b"\x11first")]
        );
        assert_eq!(
            decode_frame(&frames[1], Some(&mut peer)),
            vec![Bytes::from_static(b"\x12second")]
        );
        connection.close().await;
    }

    #[tokio::test]
    async fn handshake_transition_keeps_plaintext_before_all_encrypted_frames() {
        let key = [0x77; 32];
        let (sink, entered, permit) = RecordingOutbound::gated();
        let connection = Arc::new(test_connection(sink.clone()).await);

        let handshake_connection = connection.clone();
        let handshake = tokio::spawn(async move {
            handshake_connection
                .send_raw_and_enable_encryption(Bytes::from_static(b"\x03plaintext-handshake"), key)
                .await
                .unwrap();
        });
        entered
            .await
            .expect("plaintext handshake reaches the enqueue boundary");

        let successor = connection.clone();
        let successor_send = tokio::spawn(async move {
            successor
                .send_raw(Bytes::from_static(b"\x02encrypted-successor"))
                .await
                .unwrap();
        });
        tokio::task::yield_now().await;
        assert!(
            connection.encryption.lock().await.is_none(),
            "encryption is enabled only after the plaintext enqueue"
        );
        assert!(
            sink.frames().await.is_empty(),
            "the successor cannot interleave before the handshake"
        );

        permit.send(()).unwrap();
        handshake.await.unwrap();
        successor_send.await.unwrap();

        let frames = sink.frames().await;
        assert_eq!(
            decode_frame(&frames[0], None),
            vec![Bytes::from_static(b"\x03plaintext-handshake")]
        );
        let mut peer = BedrockEncryption::new(key);
        assert_eq!(
            decode_frame(&frames[1], Some(&mut peer)),
            vec![Bytes::from_static(b"\x02encrypted-successor")]
        );
        connection.close().await;
    }

    #[tokio::test]
    async fn cancelling_a_sender_cannot_cancel_its_already_encrypted_enqueue() {
        let key = [0x55; 32];
        let (sink, entered, permit) = RecordingOutbound::gated();
        let connection = Arc::new(test_connection(sink.clone()).await);
        connection.enable_encryption(key).await.unwrap();

        let cancelled_connection = connection.clone();
        let cancelled = tokio::spawn(async move {
            cancelled_connection
                .send_raw(Bytes::from_static(b"\x21cancelled-caller"))
                .await
        });
        entered.await.unwrap();
        cancelled.abort();
        assert!(cancelled.await.unwrap_err().is_cancelled());

        // The caller is gone, but the connection-owned writer must finish the exact frame whose
        // CTR segment was already allocated before allowing the next frame to use the stream.
        permit.send(()).unwrap();
        tokio::task::yield_now().await;
        connection
            .send_raw(Bytes::from_static(b"\x22after-cancel"))
            .await
            .unwrap();

        let frames = sink.frames().await;
        assert_eq!(frames.len(), 2);
        let mut peer = BedrockEncryption::new(key);
        assert_eq!(
            decode_frame(&frames[0], Some(&mut peer)),
            vec![Bytes::from_static(b"\x21cancelled-caller")]
        );
        assert_eq!(
            decode_frame(&frames[1], Some(&mut peer)),
            vec![Bytes::from_static(b"\x22after-cancel")]
        );
        connection.close().await;
    }

    #[tokio::test]
    async fn bounded_writer_applies_backpressure_and_cancelled_unaccepted_work_has_no_frame() {
        let (sink, entered, permit) = RecordingOutbound::gated();
        let connection = Arc::new(test_connection(sink.clone()).await);

        let first_connection = connection.clone();
        let first = tokio::spawn(async move {
            first_connection
                .send_raw(Bytes::from_static(b"\x41first"))
                .await
        });
        entered.await.unwrap();

        // The writer is blocked inside the first real enqueue. Fill its bounded input queue;
        // none of these requests has been encoded or assigned an AES-CTR segment yet.
        let mut accepted = Vec::with_capacity(OUTBOUND_QUEUE_CAPACITY);
        for value in 0..OUTBOUND_QUEUE_CAPACITY {
            let connection = connection.clone();
            accepted.push(tokio::spawn(async move {
                connection
                    .send_raw(Bytes::from(vec![0x42, value as u8]))
                    .await
            }));
        }
        tokio::task::yield_now().await;

        let blocked_connection = connection.clone();
        let mut blocked = tokio::spawn(async move {
            blocked_connection
                .send_raw(Bytes::from_static(b"\x43cancelled-before-accept"))
                .await
        });
        assert!(
            timeout(Duration::from_millis(25), &mut blocked)
                .await
                .is_err(),
            "a full bounded queue must exert backpressure"
        );
        blocked.abort();
        assert!(blocked.await.unwrap_err().is_cancelled());

        permit.send(()).unwrap();
        first.await.unwrap().unwrap();
        for send in accepted {
            send.await.unwrap().unwrap();
        }
        connection
            .send_raw(Bytes::from_static(b"\x44after-backpressure"))
            .await
            .unwrap();

        let frames = sink.frames().await;
        assert_eq!(frames.len(), OUTBOUND_QUEUE_CAPACITY + 2);
        let decoded: Vec<Bytes> = frames
            .iter()
            .flat_map(|frame| decode_frame(frame, None))
            .collect();
        assert!(
            !decoded
                .iter()
                .any(|packet| packet.as_ref() == b"\x43cancelled-before-accept"),
            "a caller cancelled while awaiting queue capacity must not emit a frame"
        );
        connection.close().await;
    }

    /// Manual throughput/allocation regression probe for the long-lived writer. Run with
    /// `cargo test -p bedrock-protocol-rs outbound_writer_throughput_benchmark -- --ignored`.
    /// It intentionally reuses one Connection and sink, so allocations/tasks per send regress
    /// visibly in a profiler without turning timing into a flaky CI assertion.
    #[tokio::test]
    #[ignore = "manual outbound writer throughput/allocation benchmark"]
    async fn outbound_writer_throughput_benchmark() {
        let sink = RecordingOutbound::immediate();
        let connection = test_connection(sink.clone()).await;
        let started = std::time::Instant::now();
        for sequence in 0..10_000u32 {
            connection
                .send_raw(Bytes::from(sequence.to_le_bytes().to_vec()))
                .await
                .unwrap();
        }
        eprintln!(
            "outbound writer: {} frames in {:?}",
            sink.frames().await.len(),
            started.elapsed()
        );
        connection.close().await;
    }

    #[tokio::test]
    async fn enqueue_failure_terminally_closes_the_ctr_connection() {
        let connection = test_connection(RecordingOutbound::failing()).await;
        connection.enable_encryption([0x66; 32]).await.unwrap();
        assert!(matches!(
            connection
                .send_raw(Bytes::from_static(b"\x31will-fail"))
                .await,
            Err(ConnectionError::RakNet(_))
        ));
        assert!(
            connection.is_closed(),
            "a failed encrypted enqueue is terminal"
        );
        assert!(matches!(
            connection
                .send_raw(Bytes::from_static(b"\x32must-not-send"))
                .await,
            Err(ConnectionError::Closed)
        ));
    }

    #[tokio::test]
    async fn duplicate_handshake_transition_writes_no_plaintext_frame_or_ctr_segment() {
        let key = [0x88; 32];
        let sink = RecordingOutbound::immediate();
        let connection = test_connection(sink.clone()).await;
        connection
            .send_raw_and_enable_encryption(Bytes::from_static(b"\x03handshake"), key)
            .await
            .unwrap();
        assert!(matches!(
            connection
                .send_raw_and_enable_encryption(Bytes::from_static(b"\x03duplicate"), key)
                .await,
            Err(ConnectionError::EncryptionError(_))
        ));
        assert_eq!(
            sink.frames().await.len(),
            1,
            "duplicate transition emits zero frames"
        );

        connection
            .send_raw(Bytes::from_static(b"\x32first-encrypted"))
            .await
            .unwrap();
        let frames = sink.frames().await;
        assert_eq!(frames.len(), 2);
        let mut peer = BedrockEncryption::new(key);
        assert_eq!(
            decode_frame(&frames[1], Some(&mut peer)),
            vec![Bytes::from_static(b"\x32first-encrypted")],
            "the first encrypted frame still uses counter zero"
        );
        connection.close().await;
    }

    #[tokio::test]
    async fn connection_send_raw_batch_and_disconnect_share_the_encrypted_wire_boundary() {
        let sink = RecordingOutbound::immediate();
        let connection = test_connection(sink.clone()).await;
        connection.set_protocol_version(924);

        connection
            .send(&ServerToClientHandshakePacket::new("plain"))
            .await
            .unwrap();
        let key = [0x19; 32];
        connection.enable_encryption(key).await.unwrap();
        connection
            .send_raw(Bytes::from_static(b"\x11raw"))
            .await
            .unwrap();
        connection
            .send_raw_batch(&[
                Bytes::from_static(b"\x12one"),
                Bytes::from_static(b"\x13two"),
            ])
            .await
            .unwrap();
        connection.disconnect("encrypted disconnect").await;

        let frames = sink.frames().await;
        assert_eq!(
            frames.len(),
            4,
            "send, send_raw, send_raw_batch, and disconnect all enqueue exactly once"
        );

        let plaintext = decode_frame(&frames[0], None);
        assert_eq!(plaintext.len(), 1);
        assert_eq!(
            plaintext[0][0],
            ServerToClientHandshakePacket::packet_id() as u8
        );

        let mut peer = BedrockEncryption::new(key);
        assert_eq!(
            decode_frame(&frames[1], Some(&mut peer)),
            vec![Bytes::from_static(b"\x11raw")]
        );
        assert_eq!(
            decode_frame(&frames[2], Some(&mut peer)),
            vec![
                Bytes::from_static(b"\x12one"),
                Bytes::from_static(b"\x13two")
            ]
        );
        let disconnect = decode_frame(&frames[3], Some(&mut peer));
        assert_eq!(disconnect.len(), 1);
        assert_eq!(disconnect[0][0], DisconnectPacket::packet_id() as u8);
        assert!(connection.is_closed());
    }
}
