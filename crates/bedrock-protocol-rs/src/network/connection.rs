//! Individual Bedrock client connection

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use rak_rs::connection::{ConnNetChan, Connection as RakConnection};
use tokio::sync::Mutex;
use tracing::{debug, info, trace, warn};

use super::error::ConnectionError;
use super::packet_codec::PacketCodec;
use crate::packet::VersionedPacket;
use crate::types::{VarIntRead, VarIntWrite};

/// A connection to a Bedrock client
///
/// Wraps a RakNet connection with packet codec and Bedrock-specific handling.
pub struct Connection {
    /// The underlying RakNet connection (used for send operations)
    inner: Arc<Mutex<RakConnection>>,
    /// Separate recv channel - allows receiving without locking inner
    /// This prevents deadlock where recv blocks while holding lock, preventing sends
    recv_channel: ConnNetChan,
    /// Client address
    address: SocketAddr,
    /// Packet codec for compression/decompression
    codec: Arc<Mutex<PacketCodec>>,
    /// Whether the connection is closed
    closed: AtomicBool,
    /// Protocol version (set after negotiation)
    protocol_version: std::sync::atomic::AtomicI32,
}

impl Connection {
    /// Create a Connection from a RakNet connection
    pub(crate) fn from_rak(rak_conn: RakConnection) -> Self {
        let address = rak_conn.address;
        // Extract the recv channel before wrapping in Mutex
        // This allows receiving packets without holding the main connection lock
        let recv_channel = rak_conn.recv_channel();
        Self {
            inner: Arc::new(Mutex::new(rak_conn)),
            recv_channel,
            address,
            codec: Arc::new(Mutex::new(PacketCodec::uncompressed())),
            closed: AtomicBool::new(false),
            protocol_version: std::sync::atomic::AtomicI32::new(0),
        }
    }

    /// Get the client's socket address
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Alias for address() to match old API
    pub fn get_socket_addr(&self) -> &SocketAddr {
        &self.address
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
        let conn = self.inner.lock().await;
        conn.is_closed().await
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
        debug!("Enabled compression for {} (threshold: {}, level: {})",
               self.address, threshold, level);
    }

    /// Send a single packet
    pub async fn send<P: VersionedPacket>(&self, packet: &P) -> Result<(), ConnectionError> {
        self.send_batch(&[packet]).await
    }

    /// Send a batch of packets
    pub async fn send_batch<P: VersionedPacket>(&self, packets: &[&P]) -> Result<(), ConnectionError> {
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

        // Encode the batch with compression
        let codec = self.codec.lock().await;
        let encoded = codec
            .encode_batch(&serialized_packets)
            .map_err(|e| ConnectionError::CompressionError(e.to_string()))?;
        drop(codec);

        // Send via RakNet (0xFE is the game packet wrapper)
        let mut frame = BytesMut::with_capacity(1 + encoded.len());
        frame.extend_from_slice(&[0xFE]);
        frame.extend_from_slice(&encoded);

        let conn = self.inner.lock().await;
        conn.send(&frame, true)
            .await
            .map_err(|e| ConnectionError::RakNet(format!("{e:?}")))?;

        trace!("Sent {} packets to {}", packets.len(), self.address);
        Ok(())
    }

    /// Send raw packet bytes (already serialized)
    pub async fn send_raw(&self, data: Bytes) -> Result<(), ConnectionError> {
        self.send_raw_batch(&[data]).await
    }

    /// Send a batch of raw game packets as a single RakNet frame.
    ///
    /// Bedrock protocol batches multiple game packets into a single 0xFE frame
    /// for efficiency. Each `data` item is a serialized game packet (varint packet ID + payload).
    pub async fn send_raw_batch(&self, packets: &[Bytes]) -> Result<(), ConnectionError> {
        if self.is_closed() {
            return Err(ConnectionError::Closed);
        }

        // Encode all packets into a single compressed batch
        let codec = self.codec.lock().await;
        let encoded = codec
            .encode_batch(packets)
            .map_err(|e| ConnectionError::CompressionError(e.to_string()))?;
        drop(codec);

        // Wrap with 0xFE game packet header
        let mut frame = BytesMut::with_capacity(1 + encoded.len());
        frame.extend_from_slice(&[0xFE]);
        frame.extend_from_slice(&encoded);

        let conn = self.inner.lock().await;
        conn.send(&frame, true).await
            .map_err(|e| ConnectionError::RakNet(format!("{e:?}")))
    }

    /// Receive raw packet bytes
    ///
    /// Returns a vector of raw packet bytes (packet ID + data).
    /// Use this when you need to handle packets dynamically.
    ///
    /// This loops internally to skip non-game packets (RakNet control messages)
    /// until it receives a game packet (0xFE wrapper) or the connection closes.
    ///
    /// IMPORTANT: This method uses a separate recv channel and does NOT hold
    /// the main connection lock while waiting for packets. This allows
    /// concurrent send operations to proceed without deadlock.
    pub async fn recv_raw(&self) -> Result<Vec<Bytes>, ConnectionError> {
        // Loop to skip non-game packets
        let max_retries = 100; // Prevent infinite loop
        for _ in 0..max_retries {
            if self.is_closed() {
                return Err(ConnectionError::Closed);
            }

            // Receive from the channel directly - no need to lock the main connection!
            // This allows concurrent sends to proceed while we wait for packets.
            let recv_result = {
                let mut channel = self.recv_channel.lock().await;
                channel.recv().await
            };

            let data = match recv_result {
                Some(data) => data,
                None => {
                    // Channel closed
                    self.closed.store(true, Ordering::Relaxed);
                    return Err(ConnectionError::Closed);
                }
            };

            // Check for game packet wrapper (0xFE)
            if data.is_empty() {
                // Empty data, try again
                continue;
            }

            if data[0] != 0xFE {
                // RakNet control packet, skip and try again
                info!("Skipping non-game packet from {}: 0x{:02X} (len={})", self.address, data[0], data.len());
                continue;
            }

            // Got a game packet! Decode the batch
            info!("Got game packet from {}: {} bytes, batch data={:02x?}",
                self.address, data.len(), &data[..data.len().min(32)]);
            let codec = self.codec.lock().await;
            let packets = codec
                .decode_batch(Bytes::from(data[1..].to_vec()))
                .map_err(|e| ConnectionError::CompressionError(e.to_string()))?;

            trace!("Received {} packets from {}", packets.len(), self.address);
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
    pub async fn recv(&self) -> Result<Vec<(u32, Bytes)>, ConnectionError> {
        let raw_packets = self.recv_raw().await?;

        let mut result = Vec::with_capacity(raw_packets.len());
        for mut packet in raw_packets {
            if packet.is_empty() {
                continue;
            }

            // Read packet ID
            let packet_id = packet
                .read_unsigned_var_int()
                .map_err(|e| ConnectionError::DecodeError(e.to_string()))?;

            result.push((packet_id, packet));
        }

        Ok(result)
    }

    /// Close the connection
    pub async fn close(&self) {
        if self.closed.swap(true, Ordering::Relaxed) {
            return; // Already closed
        }

        debug!("Closing connection to {}", self.address);
        let conn = self.inner.lock().await;
        conn.close().await;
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

    /// Get a clone of the inner connection Arc for sharing
    pub fn inner(&self) -> Arc<Mutex<RakConnection>> {
        self.inner.clone()
    }
}
