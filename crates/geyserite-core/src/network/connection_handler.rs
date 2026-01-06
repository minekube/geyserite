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

use bedrockrs_proto::connection::Connection;
use bedrockrs_proto::v786::{ProtoHelperV786, GamePackets};
use tokio::sync::mpsc;
use tracing::{debug, error, info, warn};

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
        let addr = *connection.get_socket_addr();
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
    debug!("Starting packet receive loop for {}", addr);

    // Create the packet handler
    let mut handler = PacketHandler::new(session.clone());

    // Get access to the connection through upstream
    // Note: We need mutable access to recv, so we'll handle this carefully
    loop {
        if session.is_closed() {
            break;
        }

        // Try to receive packets
        // We use recv_raw first and then decode, since we need mutable access
        match recv_packets(&session).await {
            Ok(packets) => {
                for packet in packets {
                    match handler.handle_packet(packet).await {
                        PacketResult::Handled => {
                            // Packet handled successfully
                        }
                        PacketResult::Unhandled => {
                            // Unknown packet, log but continue
                            debug!("Unhandled packet received from {}", addr);
                        }
                        PacketResult::Disconnect => {
                            // Session should be disconnected
                            debug!("Disconnecting {} due to packet handling", addr);
                            break;
                        }
                    }
                }
            }
            Err(e) => {
                // Connection error, disconnect
                if !session.is_closed() {
                    debug!("Connection error from {}: {}", addr, e);
                    session.close("Connection error").await;
                }
                break;
            }
        }
    }

    // Clean up session
    cleanup_session(&session).await;
    debug!("Session task ended for {}", addr);
}

/// Receive packets from the session's connection
///
/// This handles the complexity of getting mutable access to the connection
/// while the session is shared across tasks.
async fn recv_packets(session: &GeyserSession) -> anyhow::Result<Vec<GamePackets>> {
    // Get the connection Arc while holding the upstream lock briefly
    // We must release the parking_lot guard before any await
    let conn_arc = {
        let upstream = session.upstream();
        let upstream_guard = upstream.read();
        upstream_guard.connection()
        // upstream_guard is dropped here at end of block
    };

    // Now we can safely await with just the tokio Mutex
    let mut conn = conn_arc.lock().await;

    // Check if closed
    if conn.is_closed().await {
        return Err(anyhow::anyhow!("Connection closed"));
    }

    // Receive packets using the v786 protocol helper
    // For initial login packets (before version negotiation), v786 should work
    // since the packet structure is compatible
    let packets = conn.recv::<ProtoHelperV786>().await
        .map_err(|e| anyhow::anyhow!("Recv error: {:?}", e))?;

    Ok(packets)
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
