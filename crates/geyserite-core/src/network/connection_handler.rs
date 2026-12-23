//! Connection handler - spawns session tasks for new connections
//!
//! Ported from: org/geysermc/geyser/network/GeyserServerInitializer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GeyserServerInitializer.java
//!
//! This module receives connections from the GeyserServer accept loop and:
//! - Creates GeyserSession instances
//! - Spawns packet receive tasks
//! - Integrates with SessionManager for tracking

use std::fmt;
use std::sync::Arc;

use bedrock_protocol_rs::network::nethernet::DisconnectReason;
use bedrock_protocol_rs::network::Connection;
use tokio::sync::mpsc;
use tracing::{debug, info, trace, warn};

use geyserite_api::GeyserConnection;
use crate::geyser::Geyser;
use crate::session::GeyserSession;
use super::handler::{PacketHandler, PacketResult};
use super::protocol::DEFAULT_BEDROCK_PROTOCOL;
use crate::privacy::PrivacyPolicy;

/// Handles incoming connections and spawns session tasks
///
/// Based on Java's GeyserServerInitializer.initSession()
pub struct ConnectionHandler {
    /// Receiver for new connections from the server
    connection_rx: mpsc::Receiver<Connection>,
    /// Whether the handler is running
    running: bool,
    /// Shared runtime policy for player diagnostics.
    privacy_policy: Arc<PrivacyPolicy>,
}

impl ConnectionHandler {
    /// Create a new connection handler with the given receiver
    /// Compatibility constructor for embedders. Standalone handlers fail closed;
    /// Geyser uses [`Self::new_with_privacy_policy`] to share its live policy.
    pub fn new(connection_rx: mpsc::Receiver<Connection>) -> Self {
        Self::new_with_privacy_policy(connection_rx, Arc::new(PrivacyPolicy::new(false)))
    }

    pub(crate) fn new_with_privacy_policy(
        connection_rx: mpsc::Receiver<Connection>,
        privacy_policy: Arc<PrivacyPolicy>,
    ) -> Self {
        Self {
            connection_rx,
            running: false,
            privacy_policy,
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
        let privacy_policy = &self.privacy_policy;
        info!("Initializing session for connection from {}", privacy_policy.address(addr));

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
            warn!("Too many connections from {}, rejecting", privacy_policy.address(addr));
            session.close("Too many connections from your IP").await;
            return;
        }

        // Add to pending sessions
        session_manager.add_pending_session(session.clone());

        // Spawn the packet receive task
        let session_for_task = session.clone();
        let privacy_policy = self.privacy_policy.clone();
        let task_privacy_policy = privacy_policy.clone();
        tokio::spawn(async move {
            run_session_task(session_for_task, task_privacy_policy).await;
        });

        debug!("Session task spawned for {}", privacy_policy.address(addr));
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
async fn run_session_task(session: Arc<GeyserSession>, privacy_policy: Arc<PrivacyPolicy>) {
    let addr = session.address();
    info!("Starting packet receive loop for {}", privacy_policy.address(addr));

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
        match recv_packets(&session, &privacy_policy).await {
            Ok(packets) => {
                for (packet_id, packet_data) in packets {
                    // Ported from: org/geysermc/geyser/network/InvalidPacketHandler.java (a Netty
                    // `exceptionCaught` handler catching everything at the pipeline boundary).
                    // This port has no single boundary that every translator call passes
                    // through, so a translator panic here is caught explicitly instead of
                    // silently killing this session's task - matching Java's "Exception caught
                    // in session of {user}" / "An internal error occurred!" path, distinct from
                    // a malformed/rejected packet (Java's `IllegalPacketException`-driven
                    // "Illegal packet from {user}" / "Invalid packet received!" path, which is
                    // what `PacketResult::Disconnect` below already represents; this port uses an
                    // enum variant instead of a dedicated exception subtype for that distinction.
                    // Ported from: org/geysermc/geyser/network/netty/IllegalPacketException.java).
                    let dispatch = std::panic::AssertUnwindSafe(
                        handler.handle_packet_raw(packet_id, packet_data),
                    );
                    match futures::FutureExt::catch_unwind(dispatch).await {
                        Ok(PacketResult::Handled) => {
                            // Packet handled successfully
                        }
                        Ok(PacketResult::Unhandled) => {
                            // Unknown packet, log but continue
                            debug!("Unhandled packet received from {}", privacy_policy.address(addr));
                        }
                        Ok(PacketResult::Disconnect) => {
                            // Session should be disconnected. Idempotent - a no-op if a more
                            // specific reason was already set before returning this.
                            warn!("Illegal packet from {}", privacy_policy.address(addr));
                            session.close("Invalid packet received!").await;
                            break;
                        }
                        Err(payload) => {
                            warn!(
                                "Exception caught in session of {}: {}",
                                privacy_policy.address(addr),
                                privacy_policy.detail(panic_message(&payload))
                            );
                            session.close("An internal error occurred!").await;
                            break;
                        }
                    }
                }
            }
            Err(PacketReceiveError::Ended(reason)) => {
                // The transport says how it ended, as when a player leaves, so nobody is at fault
                info!("Connection from {} ended: {reason:?}", privacy_policy.address(addr));
                if !session.is_closed() {
                    session.close(&format!("{reason:?}")).await;
                }
                break;
            }
            Err(e) => {
                // Connection error, disconnect - always log, even if session closed
                warn!(
                    "Connection error from {}: {} ({})",
                    privacy_policy.address(addr),
                    privacy_policy.detail(&e),
                    e.reason()
                );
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
    debug!("Session task ended for {}", privacy_policy.address(addr));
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
async fn recv_packets(
    session: &GeyserSession,
    privacy_policy: &Arc<PrivacyPolicy>,
) -> Result<Vec<(u32, bytes::Bytes)>, PacketReceiveError> {
    let addr = session.address();
    trace!("recv_packets: called");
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
        return Err(conn.disconnect_reason().map_or(PacketReceiveError::AlreadyClosed, PacketReceiveError::Ended));
    }

    // Check if closed async (checks underlying rak-rs state)
    if conn.is_closed_async().await {
        debug!("Connection closed (async check) before recv");
        return Err(conn.disconnect_reason().map_or(PacketReceiveError::AlreadyClosedAsync, PacketReceiveError::Ended));
    }

    // Receive packets - returns (packet_id, raw_data) pairs
    // NOTE: This does NOT block sends - Connection uses a separate recv channel
    match conn.recv().await {
        Ok(packets) => {
            debug!("Received {} packet(s)", packets.len());
            Ok(packets)
        }
        Err(e) => {
            if let Some(reason) = conn.disconnect_reason() {
                return Err(PacketReceiveError::Ended(reason));
            }
            // Preserve the existing debug-level transport detail when enabled. It is
            // potentially address-bearing, so it must never leave this function without
            // the redacting logging context.
            let detail = format!("{e:?}");
            warn!("recv() failed for {}: {}", privacy_policy.address(addr), privacy_policy.detail(&detail));
            Err(PacketReceiveError::ReceiveFailed(detail))
        }
    }
}

/// A bounded receive failure class safe to log when player details are disabled.
#[derive(Clone)]
enum PacketReceiveError {
    Ended(DisconnectReason),
    AlreadyClosed,
    AlreadyClosedAsync,
    ReceiveFailed(String),
}

impl PacketReceiveError {
    const fn reason(&self) -> &'static str {
        match self {
            Self::Ended(_) => "connection ended",
            Self::AlreadyClosed => "connection already closed",
            Self::AlreadyClosedAsync => "connection closed during receive",
            Self::ReceiveFailed(_) => "packet receive failed",
        }
    }
}

impl fmt::Display for PacketReceiveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ended(reason) => write!(f, "Connection ended: {reason:?}"),
            Self::AlreadyClosed => f.write_str("Connection already closed"),
            Self::AlreadyClosedAsync => f.write_str("Connection closed (async)"),
            Self::ReceiveFailed(detail) => write!(f, "Recv error: {detail}"),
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

    #[test]
    fn connection_handler_source_uses_the_redacting_context_for_every_address_log() {
        let source = include_str!("connection_handler.rs");
        let production_source = source
            .split("#[cfg(test)]")
            .next()
            .expect("connection handler has production source");

        // `session.address()` must never be formatted directly in this module. Every
        // client address logging site goes through the shared atomic policy instead.
        assert!(!production_source.contains("session.address())"));
        assert!(!production_source.contains("{addr}"));
        assert!(!production_source.contains(", addr,"));
        assert_eq!(
            production_source
                .matches("privacy_policy.address(addr)")
                .count(),
            11
        );

        // Transport errors and panic text can embed the peer address, so those must
        // take the same safe formatting path rather than be logged directly.
        assert!(production_source.contains("privacy_policy.detail(panic_message(&payload))"));
        assert!(production_source.contains("privacy_policy.detail(&e)"));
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
