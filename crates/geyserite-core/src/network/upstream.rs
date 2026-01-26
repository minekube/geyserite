//! Upstream session - wrapper around the Bedrock client connection
//!
//! Ported from: org/geysermc/geyser/session/UpstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/UpstreamSession.java

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::network::Connection;
use bedrock_protocol_rs::packet::{DisconnectPacket, DisconnectFailReason, VersionedPacket};
use tracing::error;

/// Wrapper around the Bedrock server session (upstream = client → proxy direction)
///
/// Based on Java's UpstreamSession which wraps BedrockServerSession.
/// Handles:
/// - Sending packets to the Bedrock client
/// - Queueing packets that must wait until after login
/// - Connection state management
///
/// NOTE: No outer Mutex is needed because `bedrock_protocol_rs::Connection` handles
/// concurrent send/recv internally. The recv path uses a separate channel that doesn't
/// block the send path's internal lock.
pub struct UpstreamSession {
    /// The underlying connection to the Bedrock client
    /// No outer Mutex - Connection handles concurrency internally via separate send/recv paths
    connection: Arc<Connection>,

    /// The client's socket address (stored separately to avoid locking for reads)
    address: SocketAddr,

    /// Whether the session has been initialized (login complete)
    initialized: bool,

    /// Queue of packets to send after StartGame packet
    /// Some packets must be delayed until after the client receives StartGamePacket
    post_start_game_packets: Option<VecDeque<Vec<u8>>>,

    /// Protocol version negotiated with the client
    protocol_version: i32,

    /// Whether the connection has been closed (atomic for sync access)
    /// This mirrors the Connection's closed state for sync access without locking
    closed: AtomicBool,
}

impl UpstreamSession {
    /// Create a new UpstreamSession wrapping a connection
    pub fn new(connection: Connection, protocol_version: i32) -> Self {
        let address = connection.address();
        Self {
            connection: Arc::new(connection),
            address,
            initialized: false,
            post_start_game_packets: Some(VecDeque::new()),
            protocol_version,
            closed: AtomicBool::new(false),
        }
    }

    /// Send a typed packet to the Bedrock client
    ///
    /// Based on UpstreamSession.sendPacket() in Java
    pub async fn send_packet<P: VersionedPacket>(&self, packet: &P) -> anyhow::Result<()> {
        if self.connection.is_closed() {
            return Ok(()); // Silently ignore if connection is closed
        }

        self.connection.send(packet).await?;
        Ok(())
    }

    /// Send raw packet data to the Bedrock client
    pub async fn send_packet_raw(&self, data: &[u8]) -> anyhow::Result<()> {
        if self.connection.is_closed() {
            return Ok(()); // Silently ignore if connection is closed
        }

        self.connection.send_raw(bytes::Bytes::copy_from_slice(data)).await?;
        Ok(())
    }

    /// Send a packet immediately (bypasses batching)
    ///
    /// Based on UpstreamSession.sendPacketImmediately() in Java
    pub async fn send_packet_immediately<P: VersionedPacket>(&self, packet: &P) -> anyhow::Result<()> {
        // In bedrock-rs, all sends are immediate
        self.send_packet(packet).await
    }

    /// Send raw packet data immediately
    pub async fn send_packet_immediately_raw(&self, data: &[u8]) -> anyhow::Result<()> {
        // In bedrock-rs, all sends are immediate
        self.send_packet_raw(data).await
    }

    /// Disconnect the client with a reason
    ///
    /// Based on UpstreamSession.disconnect() in Java
    pub async fn disconnect(&self, reason: &str) {
        // Mark as closed
        self.closed.store(true, Ordering::Release);

        // Send DisconnectPacket with reason before closing
        let disconnect_packet = DisconnectPacket {
            reason: DisconnectFailReason::Disconnected,
            message_skipped: false,
            kick_message: reason.to_string(),
            filtered_message: String::new(),
        };

        // Send immediately before closing
        let _ = self.send_packet(&disconnect_packet).await;

        self.connection.close().await;
    }

    /// Queue a packet that must be delayed until after StartGame
    ///
    /// Based on UpstreamSession.queuePostStartGamePacket() in Java
    pub fn queue_post_start_game_packet(&mut self, packet_data: Vec<u8>) {
        if let Some(queue) = &mut self.post_start_game_packets {
            queue.push_back(packet_data);
        }
    }

    /// Take the post-start-game packet queue
    ///
    /// Returns the queue and clears it from the session.
    /// Used by GeyserSession.send_post_start_game_packets().
    pub fn take_post_start_game_queue(&mut self) -> Option<Vec<Vec<u8>>> {
        self.post_start_game_packets.take().map(|q| q.into_iter().collect())
    }

    /// Send all queued post-start-game packets
    ///
    /// Based on UpstreamSession.sendPostStartGamePackets() in Java
    pub async fn send_post_start_game_packets(&mut self) {
        if self.connection.is_closed() {
            return;
        }

        if let Some(mut queue) = self.post_start_game_packets.take() {
            while let Some(packet_data) = queue.pop_front() {
                if let Err(e) = self.send_packet_raw(&packet_data).await {
                    error!("Failed to send post-start-game packet: {}", e);
                }
            }
        }
    }

    /// Check if the connection is closed
    ///
    /// Based on UpstreamSession.isClosed() in Java
    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Check if connection is closed (async version)
    ///
    /// Also updates the local closed state from the connection
    pub async fn is_closed_async(&self) -> bool {
        if self.closed.load(Ordering::Acquire) {
            return true;
        }
        let closed = self.connection.is_closed_async().await;
        if closed {
            self.closed.store(true, Ordering::Release);
        }
        closed
    }

    /// Get the client's socket address
    ///
    /// Based on UpstreamSession.getAddress() in Java
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Get the protocol version
    ///
    /// Based on UpstreamSession.getProtocolVersion() in Java
    pub fn protocol_version(&self) -> i32 {
        self.protocol_version
    }

    /// Check if the session is initialized
    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Mark the session as initialized
    pub fn set_initialized(&mut self, initialized: bool) {
        self.initialized = initialized;
    }

    /// Forcibly close the connection channel
    ///
    /// Based on UpstreamSession.forciblyClose() in Java
    pub async fn forcibly_close(&self) {
        self.closed.store(true, Ordering::Release);
        self.connection.close().await;
    }

    /// Get a clone of the connection Arc for async operations
    ///
    /// NOTE: The Connection handles concurrency internally - no outer Mutex needed.
    /// The recv path uses a separate channel that doesn't block the send path.
    pub fn connection(&self) -> Arc<Connection> {
        Arc::clone(&self.connection)
    }

    /// Enable compression on the connection
    ///
    /// Must be called after sending NetworkSettings packet.
    /// Based on Java's setCompression() call after sending NetworkSettingsPacket.
    pub async fn enable_compression(&self, threshold: usize, level: u32) {
        self.connection.enable_compression(threshold, level).await;
    }

    /// Set the protocol version
    pub fn set_protocol_version(&mut self, version: i32) {
        self.protocol_version = version;
    }
}
