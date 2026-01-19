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
    /// Erosion is an optional protocol optimization for server-side Geyser installations
    /// that allows direct communication with the Minecraft server plugin. It is not
    /// required for standalone Geyser operation.
    ///
    /// See: org/geysermc/geyser/erosion/GeyserboundHandshakePacketHandler.java
    pub fn handle_handshake(&mut self, packet: &GeyserboundHandshakePacket) {
        let _use_tcp = packet.transport_type.socket_address.is_none();
        tracing::debug!(
            "Handling erosion handshake packet (transport: {:?})",
            if _use_tcp { "TCP" } else { "Unix socket" }
        );
        // Erosion protocol integration is not yet ported. For standalone Geyser,
        // erosion is optional - the proxy works without it by handling all protocol
        // translation locally. Erosion is primarily useful when Geyser runs as a
        // plugin on the Java server and needs optimized communication.
    }

    pub fn is_active(&self) -> bool {
        false
    }

    /// Get a reference to the session
    pub fn session(&self) -> &GeyserSession {
        &self.session
    }
}

/// Geyserbound handshake packet for erosion protocol
///
/// Ported from: org.geysermc.erosion.packet.geyserbound.GeyserboundHandshakePacket
/// (external library, not in Geyser core)
///
/// This packet is sent from the backend server plugin to Geyser to establish
/// the erosion protocol connection. It specifies the transport type to use.
#[derive(Debug, Clone)]
pub struct GeyserboundHandshakePacket {
    /// The transport type containing connection information
    pub transport_type: TransportType,
}

/// Transport type for erosion connection
///
/// Ported from: org.geysermc.erosion.packet.TransportType
///
/// Specifies how the erosion protocol should communicate:
/// - TCP: Uses the existing TCP connection (socket_address is None)
/// - Unix socket: Uses a separate Unix domain socket for lower latency
#[derive(Debug, Clone)]
pub struct TransportType {
    /// Unix socket address, or None for TCP transport
    pub socket_address: Option<String>,
}
