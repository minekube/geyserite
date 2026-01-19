//! Geyserbound handshake packet handler
//!
//! Ported from: org/geysermc/geyser/erosion/GeyserboundHandshakePacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/erosion/GeyserboundHandshakePacketHandler.java

use crate::session::GeyserSession;

/// Handshake packet handler for Erosion protocol
///
/// This handler processes the initial handshake from the backend server
/// and determines whether to use TCP or Unix socket transport.
pub struct GeyserboundHandshakePacketHandler {
    session: GeyserSession,
}

impl GeyserboundHandshakePacketHandler {
    pub fn new(session: GeyserSession) -> Self {
        Self { session }
    }

    /// Handles the handshake packet from the backend server
    ///
    /// Determines transport type (TCP vs Unix socket) and creates the appropriate
    /// packet handler implementation.
    ///
    /// Based on Java's GeyserboundHandshakePacketHandler.handleHandshake():
    /// 1. Check if TCP (socket_address is None) or Unix socket transport
    /// 2. Create GeyserboundPacketHandlerImpl with appropriate packet sender:
    ///    - TCP: GeyserErosionPacketSender
    ///    - Unix: NettyPacketSender (requires ErosionUnixListener)
    /// 3. For Unix sockets, connect via erosion listener
    /// 4. Set erosion handler on session
    /// 5. Clear chunk cache
    ///
    /// Erosion integration requires additional components (packet senders, listeners)
    /// that are not yet implemented in Rust.
    pub fn handle_handshake(&mut self, packet: &GeyserboundHandshakePacket) {
        let _use_tcp = packet.transport_type.socket_address.is_none();
        tracing::debug!(
            "Handling erosion handshake packet (transport: {:?})",
            if _use_tcp { "TCP" } else { "Unix socket" }
        );
        // Erosion protocol integration pending - requires:
        // - GeyserErosionPacketSender for TCP transport
        // - ErosionUnixListener for Unix socket transport
        // - GeyserboundPacketHandlerImpl
    }

    pub fn is_active(&self) -> bool {
        false
    }

    /// Get a reference to the session
    pub fn session(&self) -> &GeyserSession {
        &self.session
    }
}

/// Placeholder for GeyserboundHandshakePacket
/// TODO: Port from org.geysermc.erosion.packet.geyserbound.GeyserboundHandshakePacket
#[derive(Debug, Clone)]
pub struct GeyserboundHandshakePacket {
    pub transport_type: TransportType,
}

/// Transport type for erosion connection
#[derive(Debug, Clone)]
pub struct TransportType {
    pub socket_address: Option<String>,
}
