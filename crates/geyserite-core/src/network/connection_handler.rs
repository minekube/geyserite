//! Connection handler - spawns session tasks for new connections
//!
//! Ported from: org/geysermc/geyser/network/GeyserServerInitializer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GeyserServerInitializer.java
//!
//! This module receives connections from the GeyserServer accept loop and:
//! - Creates GeyserSession instances
//! - Spawns packet receive tasks
//! - Integrates with SessionManager for tracking

use std::sync::Arc;

use bedrock_protocol_rs::network::Connection;
use tokio::sync::mpsc;
use tracing::{debug, info, trace, warn};

use geyserite_api::GeyserConnection;
use crate::geyser::Geyser;
use crate::session::GeyserSession;
use super::handler::{PacketHandler, PacketResult};
use super::protocol::DEFAULT_BEDROCK_PROTOCOL;

/// Handles incoming connections and spawns session tasks
///
/// Based on Java's GeyserServerInitializer.initSession()
pub struct ConnectionHandler {
    /// Receiver for new connections from the server
    connection_rx: mpsc::Receiver<Connection>,
    /// Whether the handler is running
    running: bool,
}

impl ConnectionHandler {
    /// Create a new connection handler with the given receiver
    pub fn new(connection_rx: mpsc::Receiver<Connection>) -> Self {
        Self {
            connection_rx,
            running: false,
        }
    }

    /// Run the connection handler loop
    ///
    /// This receives connections from the channel and spawns session tasks for each.
    /// Based on the main loop in Java's GeyserServerInitializer.
    pub async fn run(&mut self) {
        self.running = true;
        info!("Connection handler started");

        while self.running {
            match self.connection_rx.recv().await {
                Some(connection) => {
                    self.handle_connection(connection).await;
                }
                None => {
                    // Channel closed, stop the handler
                    debug!("Connection channel closed, stopping handler");
                    break;
                }
            }
        }

        self.running = false;
        info!("Connection handler stopped");
    }

    /// Handle a new connection by creating a session and spawning a packet task
    ///
    /// Based on GeyserServerInitializer.initSession()
    async fn handle_connection(&self, connection: Connection) {
        let addr = connection.address();
        info!("Initializing session for connection from {}", addr);

        // Get the inventory translator registry from Geyser
        let inventory_registry = Geyser::instance().inventory_translator_registry().clone();

        // Create the session with default protocol version
        // The actual version will be negotiated in RequestNetworkSettings
        let session = Arc::new(GeyserSession::new(
            connection,
            DEFAULT_BEDROCK_PROTOCOL,
            inventory_registry,
        ));

        // Store weak self reference for scheduled task access
        session.set_self_ref(&session);

        // Initialize packet capture if enabled
        #[cfg(feature = "packet-capture")]
        {
            let config = Geyser::instance().config();
            session.init_packet_capture(&config.advanced.packet_capture);
        }

        // Check rate limiting
        let session_manager = Geyser::instance().session_manager();
        if session_manager.reached_max_connections(&session) {
            warn!("Too many connections from {}, rejecting", addr);
            session.close("Too many connections from your IP").await;
            return;
        }

        // Add to pending sessions
        session_manager.add_pending_session(session.clone());

        // Spawn the packet receive task
        let session_for_task = session.clone();
        tokio::spawn(async move {
            run_session_task(session_for_task).await;
        });

        debug!("Session task spawned for {}", addr);
    }

    /// Stop the connection handler
    pub fn stop(&mut self) {
        self.running = false;
    }
}

/// Run the packet receive loop for a session
///
/// Based on the packet handling loop that would be in CloudburstMC/Protocol's session.
/// This function:
/// 1. Creates a PacketHandler for the session
/// 2. Continuously receives packets from the connection
/// 3. Dispatches packets to the handler
/// 4. Handles disconnection
async fn run_session_task(session: Arc<GeyserSession>) {
    let addr = session.address();
    info!("Starting packet receive loop for {}", addr);

    // Spawn a tick loop (20 TPS = 50ms interval) for entity lerping and other periodic updates
    let tick_session = session.clone();
    let tick_handle = tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(50));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if tick_session.is_closed() {
                break;
            }
            tick_session.tick();
        }
    });

    // Create the packet handler
    let mut handler = PacketHandler::new(session.clone());

    // Get access to the connection through upstream
    // Note: We need mutable access to recv, so we'll handle this carefully
    loop {
        if session.is_closed() {
            break;
        }

        // Try to receive packets
        // We receive (packet_id, raw_data) tuples
        match recv_packets(&session).await {
            Ok(packets) => {
                for (packet_id, packet_data) in packets {
                    // Ported from: org/geysermc/geyser/network/InvalidPacketHandler.java (a Netty
                    // `exceptionCaught` handler catching everything at the pipeline boundary).
                    // This port has no single boundary that every translator call passes
                    // through, so a translator panic here is caught explicitly instead of
                    // silently killing this session's task - matching Java's "Exception caught
                    // in session of {user}" / "An internal error occurred!" path, distinct from
                    // a malformed/rejected packet (Java's `IllegalPacketException`-driven
                    // "Illegal packet from {user}" / "Invalid packet received!" path - see
                    // org/geysermc/geyser/network/netty/IllegalPacketException.java - which is
                    // what `PacketResult::Disconnect` below already represents; this port uses an
                    // enum variant instead of a dedicated exception subtype for that
                    // distinction).
                    let dispatch = std::panic::AssertUnwindSafe(
                        handler.handle_packet_raw(packet_id, packet_data),
                    );
                    match futures::FutureExt::catch_unwind(dispatch).await {
                        Ok(PacketResult::Handled) => {
                            // Packet handled successfully
                        }
                        Ok(PacketResult::Unhandled) => {
                            // Unknown packet, log but continue
                            debug!("Unhandled packet received from {}", addr);
                        }
                        Ok(PacketResult::Disconnect) => {
                            // Session should be disconnected. Idempotent - a no-op if a more
                            // specific reason was already set before returning this.
                            warn!("Illegal packet from {}", addr);
                            session.close("Invalid packet received!").await;
                            break;
                        }
                        Err(payload) => {
                            warn!("Exception caught in session of {}: {:?}", addr, panic_message(&payload));
                            session.close("An internal error occurred!").await;
                            break;
                        }
                    }
                }
            }
            Err(e) => {
                // Connection error, disconnect - always log, even if session closed
                warn!("Connection error from {}: {}", addr, e);
                if !session.is_closed() {
                    session.close("Connection error").await;
                }
                break;
            }
        }
    }

    // Stop the tick loop
    tick_handle.abort();

    // Clean up session
    cleanup_session(&session).await;
    debug!("Session task ended for {}", addr);
}

/// Receive packets from the session's connection
///
/// This handles the complexity of getting access to the connection
/// while the session is shared across tasks.
/// Returns: Vec<(packet_id, raw_packet_data)>
///
/// NOTE: No outer Mutex is needed because the Connection handles concurrent
/// send/recv internally. The recv path uses a separate channel that doesn't
/// block the send path.
async fn recv_packets(session: &GeyserSession) -> anyhow::Result<Vec<(u32, bytes::Bytes)>> {
    trace!("recv_packets: called for {}", session.address());
    // Get the connection Arc while holding the upstream lock briefly
    // We must release the parking_lot guard before any await
    let conn = {
        let upstream = session.upstream();
        let upstream_guard = upstream.read();
        upstream_guard.connection()
        // upstream_guard is dropped here at end of block
    };

    // Check if closed (synchronous check)
    if conn.is_closed() {
        debug!("Connection already closed before recv");
        return Err(anyhow::anyhow!("Connection already closed"));
    }

    // Check if closed async (checks underlying rak-rs state)
    if conn.is_closed_async().await {
        debug!("Connection closed (async check) before recv");
        return Err(anyhow::anyhow!("Connection closed (async)"));
    }

    // Receive packets - returns (packet_id, raw_data) pairs
    // NOTE: This does NOT block sends - Connection uses a separate recv channel
    match conn.recv().await {
        Ok(packets) => {
            debug!("Received {} packet(s)", packets.len());
            Ok(packets)
        }
        Err(e) => {
            warn!("recv() failed: {:?}", e);
            Err(anyhow::anyhow!("Recv error: {:?}", e))
        }
    }
}

/// Extracts a human-readable message from a caught panic payload, for logging only.
fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
    if let Some(s) = payload.downcast_ref::<&str>() {
        s
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.as_str()
    } else {
        "<non-string panic payload>"
    }
}

/// Clean up a session after disconnection
async fn cleanup_session(session: &GeyserSession) {
    let session_manager = Geyser::instance().session_manager();

    // Remove from pending or active sessions
    let geyser_id = session.geyser_id();
    session_manager.remove_pending_session(geyser_id);

    // If the session was fully logged in, also remove from active sessions
    if session.is_logged_in() {
        let uuid = session.uuid();
        if !uuid.is_nil() {
            session_manager.remove_session(&uuid);
        }
    }

    // Close the session if not already closed
    if !session.is_closed() {
        session.close("Session cleanup").await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_panic_message_extracts_str_and_string_payloads() {
        let str_payload: Box<dyn std::any::Any + Send> = Box::new("boom");
        assert_eq!(panic_message(str_payload.as_ref()), "boom");

        let string_payload: Box<dyn std::any::Any + Send> = Box::new(String::from("kaboom"));
        assert_eq!(panic_message(string_payload.as_ref()), "kaboom");

        let other_payload: Box<dyn std::any::Any + Send> = Box::new(42_i32);
        assert_eq!(panic_message(other_payload.as_ref()), "<non-string panic payload>");
    }

    /// Regression test for the exact mechanism `run_session_task`'s per-packet dispatch relies
    /// on: a panic inside an awaited future must be caught as `Err`, not propagate and kill the
    /// session task, matching Java's `InvalidPacketHandler` catching translator exceptions at
    /// the pipeline boundary instead of crashing the connection.
    #[tokio::test]
    async fn test_catch_unwind_catches_panic_in_awaited_future() {
        async fn translate_and_panic() -> u8 {
            panic!("simulated translator bug");
        }

        let dispatch = std::panic::AssertUnwindSafe(translate_and_panic());
        let result = futures::FutureExt::catch_unwind(dispatch).await;
        assert!(result.is_err());
        if let Err(payload) = result {
            assert_eq!(panic_message(payload.as_ref()), "simulated translator bug");
        }
    }

    #[tokio::test]
    async fn test_catch_unwind_passes_through_normal_result() {
        async fn translate_ok() -> PacketResult {
            PacketResult::Handled
        }

        let dispatch = std::panic::AssertUnwindSafe(translate_ok());
        let result = futures::FutureExt::catch_unwind(dispatch).await;
        assert!(matches!(result, Ok(PacketResult::Handled)));
    }
}
