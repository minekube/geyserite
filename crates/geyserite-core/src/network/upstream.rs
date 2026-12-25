//! Upstream session - wrapper around the Bedrock client connection
//!
//! Ported from: org/geysermc/geyser/session/UpstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/UpstreamSession.java
//!
//! Uses a channel-based send path to avoid lock contention and ensure
//! reliable packet delivery. Packets are queued to a channel and sent
//! by a dedicated background task, similar to DownstreamSession.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use bedrock_protocol_rs::network::Connection;
use bedrock_protocol_rs::packet::{DisconnectPacket, DisconnectFailReason, VersionedPacket};
use bytes::Bytes;
use tokio::sync::mpsc;
use tracing::error;

/// Sender handle for queueing Bedrock packets
///
/// This is cloneable and can be used from sync contexts to queue packets
/// for sending by the background task.
#[derive(Clone)]
pub struct UpstreamSender {
    send_tx: mpsc::UnboundedSender<Bytes>,
    /// How many packets wait, the channel can't tell
    queued: Arc<AtomicUsize>,
}

impl UpstreamSender {
    /// Queue raw packet bytes for sending
    ///
    /// This is non-blocking - packets are queued and sent asynchronously
    /// by the background send task.
    pub fn send(&self, data: Bytes) -> Result<(), ()> {
        self.queued.fetch_add(1, Ordering::Relaxed);
        self.send_tx.send(data).map_err(|_| ())
    }
}

/// Background task that batches outgoing packets and sends them as
/// combined Bedrock game packet frames.
///
/// Bedrock protocol expects multiple game packets per 0xFE RakNet frame.
/// This task collects packets for a short window (up to 10ms or 64 packets)
/// then sends them as a single batch, reducing RakNet frame overhead.
async fn run_upstream_send_task(
    mut rx: mpsc::UnboundedReceiver<Bytes>,
    conn: Arc<Connection>,
    closed: Arc<AtomicBool>,
    queued: Arc<AtomicUsize>,
) {
    const MAX_BATCH_SIZE: usize = 32;

    let mut batch: Vec<Bytes> = Vec::with_capacity(MAX_BATCH_SIZE);

    loop {
        // Wait for the first packet
        let first = match rx.recv().await {
            Some(data) => data,
            None => break,
        };

        if closed.load(Ordering::Acquire) || conn.is_closed() {
            closed.store(true, Ordering::Release);
            break;
        }

        batch.clear();
        batch.push(first);

        // Drain any immediately available packets (no waiting)
        while batch.len() < MAX_BATCH_SIZE {
            match rx.try_recv() {
                Ok(data) => batch.push(data),
                Err(_) => break,
            }
        }

        // Send the batch as a single RakNet frame
        if let Err(e) = conn.send_raw_batch(&batch).await {
            tracing::error!("[UPSTREAM SEND] Batch send failed ({} packets): {:?}", batch.len(), e);
            closed.store(true, Ordering::Release);
            break;
        }
        queued.fetch_sub(batch.len(), Ordering::Relaxed);
    }
}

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

    /// Sender handle for queueing packets (non-blocking, channel-based)
    sender: UpstreamSender,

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
    closed: Arc<AtomicBool>,
}

impl UpstreamSession {
    /// Create a new UpstreamSession wrapping a connection
    ///
    /// Spawns a background task to process outgoing packets from the send channel.
    pub fn new(connection: Connection, protocol_version: i32) -> Self {
        let address = connection.address();
        let conn = Arc::new(connection);
        let closed = Arc::new(AtomicBool::new(false));

        // Create the send channel
        let (send_tx, send_rx) = mpsc::unbounded_channel();
        let queued = Arc::new(AtomicUsize::new(0));
        let sender = UpstreamSender { send_tx, queued: queued.clone() };

        // Spawn the background send task
        let conn_clone = conn.clone();
        let closed_clone = closed.clone();
        tokio::spawn(async move {
            run_upstream_send_task(send_rx, conn_clone, closed_clone, queued).await;
        });

        Self {
            connection: conn,
            sender,
            address,
            initialized: false,
            post_start_game_packets: Some(VecDeque::new()),
            protocol_version,
            closed,
        }
    }

    /// Get a clone of the sender handle for queueing packets
    ///
    /// The sender can be used from sync contexts to queue packets
    /// for sending by the background task.
    pub fn sender(&self) -> UpstreamSender {
        self.sender.clone()
    }

    /// Queue raw packet bytes for sending
    ///
    /// This is non-blocking - packets are queued and sent asynchronously
    /// by the background send task, avoiding lock contention with recv.
    pub fn queue_send(&self, data: Bytes) -> Result<(), ()> {
        self.sender.send(data)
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

    /// How many packets wait to be sent
    pub fn queued(&self) -> usize {
        self.sender.queued.load(Ordering::Relaxed)
    }

    /// Get the closed flag Arc for sharing with background tasks
    pub fn closed_flag(&self) -> Arc<AtomicBool> {
        self.closed.clone()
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
