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
    pub fn handle_handshake(&mut self, _packet: GeyserboundHandshakePacket) {
        // TODO: Implement handshake handling
        // - Check transport type (TCP vs Unix socket)
        // - Create GeyserboundPacketHandlerImpl with appropriate packet sender
        // - Set erosion handler on session
        // - Clear chunk cache
        tracing::debug!("Handling erosion handshake packet");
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
