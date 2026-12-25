//! The connection to the Bedrock client
//!
//! Ported from: org/geysermc/geyser/session/UpstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/UpstreamSession.java
//!
//! Packets are queued for a task that sends them, so sending never waits and keeps their order.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bedrock_protocol_rs::network::Connection;
use bytes::Bytes;
use tokio::sync::mpsc;

use super::game_outcome_reporter::PlayerOutcome;
use super::protocol::is_supported;

/// How many packets are sent together at most
const MAX_BATCH_SIZE: usize = 32;

/// How long a client has to leave after it was told to. Like in Cloudburst's `BedrockPeer`.
const LEAVE_TIMEOUT: Duration = Duration::from_secs(10);

enum Outgoing {
    Packet(Bytes),
    Close,
}

/// Sends the packets. Everything that is there already goes out as one batch.
async fn send_packets(mut outgoing: mpsc::UnboundedReceiver<Outgoing>, connection: Arc<Connection>, closed: Arc<AtomicBool>) {
    let mut batch = Vec::with_capacity(MAX_BATCH_SIZE);
    let mut open = true;
    while open {
        let mut next = outgoing.recv().await;
        while let Some(Outgoing::Packet(packet)) = next {
            batch.push(packet);
            next = if batch.len() < MAX_BATCH_SIZE { outgoing.try_recv().ok() } else { None };
        }
        // Without a packet the queue itself ended
        open = !matches!(next, Some(Outgoing::Close)) && !batch.is_empty();
        if !batch.is_empty() {
            if let Err(error) = connection.send_raw_batch(&batch).await {
                tracing::debug!("Failed to send {} packets to the Bedrock client: {error:?}", batch.len());
                open = false;
            }
            batch.clear();
        }
    }
    closed.store(true, Ordering::Release);

    // The client closes the connection when it read why
    let left = async {
        while !connection.is_closed_async().await {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    let _ = tokio::time::timeout(LEAVE_TIMEOUT, left).await;
    connection.close().await;
}

pub struct UpstreamSession {
    connection: Arc<Connection>,
    outgoing: mpsc::UnboundedSender<Outgoing>,
    address: SocketAddr,
    /// Whether the client loaded the world
    initialized: bool,
    /// Packets the client only understands once it knows the game. `None` as soon as it does.
    post_start_game_packets: Option<Vec<Bytes>>,
    protocol_version: i32,
    closed: Arc<AtomicBool>,
    /// What to tell the external signaling service about this player, if it sent them
    outcome: Option<PlayerOutcome>,
}

impl UpstreamSession {
    pub fn new(connection: Connection, protocol_version: i32) -> Self {
        let address = connection.address();
        let connection = Arc::new(connection);
        let closed = Arc::new(AtomicBool::new(false));
        let (outgoing, packets) = mpsc::unbounded_channel();
        tokio::spawn(send_packets(packets, connection.clone(), closed.clone()));
        Self {
            connection,
            outgoing,
            address,
            initialized: false,
            post_start_game_packets: Some(Vec::new()),
            protocol_version,
            closed,
            outcome: None,
        }
    }

    /// Queues a packet with its id. Returns whether the connection is still open.
    pub fn send(&self, packet: Bytes) -> bool {
        !self.is_closed() && self.outgoing.send(Outgoing::Packet(packet)).is_ok()
    }

    /// Queues a packet for when the client knows the game
    pub fn queue_post_start_game_packet(&mut self, packet: Bytes) {
        match &mut self.post_start_game_packets {
            Some(queue) => queue.push(packet),
            None => {
                self.send(packet);
            }
        }
    }

    pub(super) fn set_outcome(&mut self, outcome: PlayerOutcome) {
        self.outcome = Some(outcome);
    }

    /// The client is in the game
    pub fn joined_game(&self) {
        if let Some(outcome) = &self.outcome {
            outcome.joined();
        }
    }

    /// The client is about to be told that it has to leave
    pub fn sent_away(&self) {
        if let Some(outcome) = &self.outcome {
            outcome.sent_away(is_supported(self.protocol_version));
        }
    }

    pub fn send_post_start_game_packets(&mut self) {
        for packet in self.post_start_game_packets.take().into_iter().flatten() {
            self.send(packet);
        }
    }

    /// Closes the connection after everything queued was sent and the client had time to leave.
    /// Returns whether it was open.
    pub fn close(&self) -> bool {
        let was_open = !self.closed.swap(true, Ordering::AcqRel);
        if was_open {
            let _ = self.outgoing.send(Outgoing::Close);
        }
        was_open
    }

    /// Closes the connection right away, without telling the client why
    pub fn forcibly_close(&self) {
        self.closed.store(true, Ordering::Release);
        let connection = self.connection.clone();
        tokio::spawn(async move { connection.close().await });
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire) || self.connection.is_closed()
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Replaces the address by the one a proxy tells
    pub fn set_address(&mut self, address: SocketAddr) {
        self.address = address;
    }

    pub fn protocol_version(&self) -> i32 {
        self.protocol_version
    }

    pub fn set_protocol_version(&mut self, version: i32) {
        self.protocol_version = version;
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn set_initialized(&mut self, initialized: bool) {
        self.initialized = initialized;
    }

    /// The connection itself, for reading and for what has to happen between two packets
    pub fn connection(&self) -> Arc<Connection> {
        Arc::clone(&self.connection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn nothing_is_sent_after_it_was_closed() {
        let upstream = UpstreamSession::new(Connection::for_test().await, 0);
        assert!(upstream.send(Bytes::from_static(b"\x05")));
        assert!(upstream.close());
        assert!(upstream.is_closed());
        assert!(!upstream.close());
        assert!(!upstream.send(Bytes::from_static(b"\x05")));
    }

    #[tokio::test]
    async fn packets_wait_for_the_game_only_once() {
        let mut upstream = UpstreamSession::new(Connection::for_test().await, 0);
        upstream.queue_post_start_game_packet(Bytes::from_static(b"\x05"));
        assert_eq!(upstream.post_start_game_packets.as_ref().map(Vec::len), Some(1));
        upstream.send_post_start_game_packets();
        upstream.queue_post_start_game_packet(Bytes::from_static(b"\x05"));
        assert!(upstream.post_start_game_packets.is_none());
    }
}
