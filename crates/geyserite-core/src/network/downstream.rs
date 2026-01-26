//! Downstream session - wrapper around the Java server connection
//!
//! Ported from: org/geysermc/geyser/session/DownstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/DownstreamSession.java
//!
//! This module wraps the Java protocol client connection and provides
//! a high-level interface for sending packets to the Java server.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};

use bytes::BytesMut;
use geyserite_protocol_java::{JavaClient, JavaProtocolError, ProtocolState};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::serverbound::{
    ServerboundKeepAlivePacket, ServerboundPongPacket, ServerboundChatPacket,
    ServerboundChatCommandPacket, ServerboundClientCommandPacket, ServerboundSwingPacket,
    ServerboundClientInformationPacket, ClientCommand, Hand,
    ServerboundCookieResponsePacket, ServerboundAcceptTeleportationPacket,
    ServerboundMovePlayerPosPacket, ServerboundMovePlayerPosRotPacket,
    ServerboundMovePlayerRotPacket, ServerboundChunkBatchReceivedPacket,
    ServerboundAcceptCodeOfConductPacket, ServerboundCustomPayloadPacket,
    ServerboundResourcePackResponsePacket, ResourcePackResponseStatus,
    ServerboundPlayerActionPacket, PlayerActionStatus, Direction,
    ServerboundInteractPacket, ServerboundContainerClosePacket,
    ServerboundPlayerCommandPacket, PlayerState,
    ServerboundPlayerAbilitiesPacket, ServerboundSetCarriedItemPacket,
};
use tokio::sync::Mutex;
use tracing::{debug, info};

/// Convert ProtocolState to u8 for atomic storage
fn state_to_u8(state: ProtocolState) -> u8 {
    match state {
        ProtocolState::Handshake => 0,
        ProtocolState::Status => 1,
        ProtocolState::Login => 2,
        ProtocolState::Configuration => 3,
        ProtocolState::Game => 4,
    }
}

/// Convert u8 back to ProtocolState
fn u8_to_state(val: u8) -> ProtocolState {
    match val {
        0 => ProtocolState::Handshake,
        1 => ProtocolState::Status,
        2 => ProtocolState::Login,
        3 => ProtocolState::Configuration,
        4 => ProtocolState::Game,
        _ => ProtocolState::Login, // Fallback
    }
}

/// Wrapper around the Java server connection (downstream = proxy → server direction)
///
/// Based on Java's DownstreamSession which wraps MCProtocolLib's ClientSession.
/// Handles:
/// - Sending packets to the Java server
/// - Connection state management
/// - Protocol state transitions
pub struct DownstreamSession {
    /// The underlying Java protocol client
    client: Arc<Mutex<JavaClient>>,
    /// Server address
    address: SocketAddr,
    /// Protocol state tracked separately for lock-free reads
    /// This is kept in sync with the client's state
    /// Wrapped in Arc so clones share the same state
    state: Arc<AtomicU8>,
    /// Weak reference to parent session (for packet capture)
    #[cfg(feature = "packet-capture")]
    session_ref: std::sync::Weak<crate::session::GeyserSession>,
}

impl Clone for DownstreamSession {
    fn clone(&self) -> Self {
        Self {
            client: self.client.clone(),
            address: self.address,
            state: self.state.clone(),  // Share the same atomic state
            #[cfg(feature = "packet-capture")]
            session_ref: self.session_ref.clone(),
        }
    }
}

impl DownstreamSession {
    /// Create a new DownstreamSession by connecting to a Java server
    ///
    /// Based on Java's DownstreamSession constructor and connectDownstream() logic.
    #[cfg(not(feature = "packet-capture"))]
    pub async fn connect(address: SocketAddr) -> Result<Self, JavaProtocolError> {
        info!("Connecting to Java server at {}", address);

        let mut client = JavaClient::new(address);
        client.connect().await?;

        // Get initial state from the client
        let initial_state = client.state();

        debug!("Connected to Java server at {}", address);

        Ok(Self {
            client: Arc::new(Mutex::new(client)),
            address,
            state: Arc::new(AtomicU8::new(state_to_u8(initial_state))),
        })
    }

    /// Create a new DownstreamSession by connecting to a Java server (with packet capture support)
    ///
    /// Based on Java's DownstreamSession constructor and connectDownstream() logic.
    #[cfg(feature = "packet-capture")]
    pub async fn connect(
        address: SocketAddr,
        session_ref: std::sync::Weak<crate::session::GeyserSession>,
    ) -> Result<Self, JavaProtocolError> {
        info!("Connecting to Java server at {}", address);

        let mut client = JavaClient::new(address);
        client.connect().await?;

        // Get initial state from the client
        let initial_state = client.state();

        debug!("Connected to Java server at {}", address);

        Ok(Self {
            client: Arc::new(Mutex::new(client)),
            address,
            state: Arc::new(AtomicU8::new(state_to_u8(initial_state))),
            session_ref,
        })
    }

    /// Send a raw packet to the Java server
    ///
    /// Based on DownstreamSession.sendPacket() in Java
    pub async fn send_packet(&self, packet: &RawPacket) -> Result<(), JavaProtocolError> {
        // Capture packet if recording enabled
        #[cfg(feature = "packet-capture")]
        if let Some(session) = self.session_ref.upgrade() {
            if let Some(recorder) = session.packet_recorder() {
                let packet_name = format!("JavaPacket_{:#x}", packet.id);
                let state = self.state_sync();
                recorder.record_java_egress(
                    packet.id as u32,
                    &packet_name,
                    &format!("{:?}", state),
                    &packet.data,
                );
            }
        }

        let mut client = self.client.lock().await;
        if !client.is_connected() {
            return Err(JavaProtocolError::ConnectionClosed);
        }
        client.send_raw(packet).await
    }

    /// Receive a raw packet from the Java server
    ///
    /// Returns None if no complete packet is available yet.
    pub async fn recv_packet(&self) -> Result<Option<RawPacket>, JavaProtocolError> {
        let mut client = self.client.lock().await;
        if !client.is_connected() {
            return Err(JavaProtocolError::ConnectionClosed);
        }
        client.recv_raw().await
    }

    /// Receive a raw packet with timeout
    ///
    /// Returns Ok(Some(packet)) if a packet was received,
    /// Ok(None) if timeout elapsed, Err if connection error.
    pub async fn recv_packet_timeout(&self, timeout: std::time::Duration) -> Result<Option<(i32, bytes::Bytes)>, JavaProtocolError> {
        match tokio::time::timeout(timeout, self.recv_packet()).await {
            Ok(Ok(Some(packet))) => Ok(Some((packet.id, packet.data))),
            Ok(Ok(None)) => Ok(None),
            Ok(Err(e)) => Err(e),
            Err(_) => Ok(None), // Timeout
        }
    }

    /// Check if connected (sync version using try_lock)
    pub fn is_closed_sync(&self) -> bool {
        match self.client.try_lock() {
            Ok(client) => !client.is_connected(),
            Err(_) => false, // Assume connected if can't get lock
        }
    }

    /// Get protocol state (lock-free read from atomic)
    ///
    /// This reads the state from an atomic variable that is kept in sync
    /// with the client's state, avoiding lock contention issues.
    pub fn state_sync(&self) -> ProtocolState {
        u8_to_state(self.state.load(Ordering::Acquire))
    }

    /// Disconnect from the Java server
    ///
    /// Based on DownstreamSession.disconnect() in Java
    pub async fn disconnect(&self) {
        debug!("Disconnecting from Java server at {}", self.address);
        let mut client = self.client.lock().await;
        client.disconnect().await;
    }

    /// Check if the connection is closed
    ///
    /// Based on DownstreamSession.isClosed() in Java
    pub async fn is_closed(&self) -> bool {
        let client = self.client.lock().await;
        !client.is_connected()
    }

    /// Get the current protocol state
    pub async fn state(&self) -> ProtocolState {
        let client = self.client.lock().await;
        client.state()
    }

    /// Set the protocol state
    ///
    /// Updates both the client's internal state and the atomic state
    /// for lock-free reads via state_sync().
    pub async fn set_state(&self, state: ProtocolState) {
        // Update atomic first for immediate visibility
        self.state.store(state_to_u8(state), Ordering::Release);
        // Then update the client
        let mut client = self.client.lock().await;
        client.set_state(state);
    }

    /// Set the protocol state (sync version for use in handlers)
    ///
    /// Only updates the atomic state - use this when you're already
    /// holding the client lock and will update it separately.
    pub fn set_state_sync(&self, state: ProtocolState) {
        self.state.store(state_to_u8(state), Ordering::Release);
    }

    /// Enable compression with the given threshold
    pub async fn enable_compression(&self, threshold: i32) {
        let mut client = self.client.lock().await;
        client.enable_compression(threshold);
    }

    /// Enable encryption with the given shared secret
    pub async fn enable_encryption(&self, shared_secret: &[u8]) {
        let mut client = self.client.lock().await;
        client.enable_encryption(shared_secret);
    }

    /// Get the server address
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Get a clone of the client Arc for sharing
    pub fn client(&self) -> Arc<Mutex<JavaClient>> {
        Arc::clone(&self.client)
    }

    // ==================== Typed Packet Sending ====================

    /// Send a client command (respawn, request stats)
    ///
    /// Used by BedrockRespawnTranslator and BedrockShowCreditsTranslator
    pub async fn send_client_command(&self, command: ClientCommand) -> Result<(), JavaProtocolError> {
        let packet = ServerboundClientCommandPacket::new(command);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundClientCommandPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send arm swing animation
    ///
    /// Used by BedrockAnimateTranslator
    pub async fn send_swing(&self, hand: Hand) -> Result<(), JavaProtocolError> {
        let packet = ServerboundSwingPacket::new(hand);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundSwingPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send chat message
    ///
    /// Used by BedrockTextTranslator
    pub async fn send_chat(&self, message: String) -> Result<(), JavaProtocolError> {
        let packet = ServerboundChatPacket::new(message);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundChatPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send chat command
    ///
    /// Used by BedrockCommandRequestTranslator
    pub async fn send_command(&self, command: String) -> Result<(), JavaProtocolError> {
        let packet = ServerboundChatCommandPacket::new(command);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundChatCommandPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send client information (locale, view distance, etc.)
    ///
    /// Used by BedrockRequestChunkRadiusTranslator
    pub async fn send_client_information(&self, locale: String, view_distance: i8) -> Result<(), JavaProtocolError> {
        let packet = ServerboundClientInformationPacket::new(locale, view_distance);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundClientInformationPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send keep alive response
    pub async fn send_keep_alive(&self, id: i64) -> Result<(), JavaProtocolError> {
        let packet = ServerboundKeepAlivePacket::new(id);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundKeepAlivePacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send pong response
    pub async fn send_pong(&self, id: i32) -> Result<(), JavaProtocolError> {
        let packet = ServerboundPongPacket::new(id);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundPongPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send cookie response
    ///
    /// Used by JavaCookieRequestTranslator
    pub async fn send_cookie_response(&self, key: String, payload: Option<Vec<u8>>) -> Result<(), JavaProtocolError> {
        let packet = ServerboundCookieResponsePacket::new(key, payload);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundCookieResponsePacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send teleport confirmation
    ///
    /// Used by JavaPlayerPositionTranslator
    pub async fn send_accept_teleportation(&self, teleport_id: i32) -> Result<(), JavaProtocolError> {
        let packet = ServerboundAcceptTeleportationPacket::new(teleport_id);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundAcceptTeleportationPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send player position update
    pub async fn send_player_position(&self, x: f64, y: f64, z: f64, on_ground: bool) -> Result<(), JavaProtocolError> {
        let packet = ServerboundMovePlayerPosPacket::new(x, y, z, on_ground, false);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundMovePlayerPosPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send player position and rotation update
    pub async fn send_player_position_rotation(&self, x: f64, y: f64, z: f64, yaw: f32, pitch: f32, on_ground: bool) -> Result<(), JavaProtocolError> {
        let packet = ServerboundMovePlayerPosRotPacket::new(x, y, z, yaw, pitch, on_ground, false);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundMovePlayerPosRotPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send player rotation update
    pub async fn send_player_rotation(&self, yaw: f32, pitch: f32, on_ground: bool) -> Result<(), JavaProtocolError> {
        let packet = ServerboundMovePlayerRotPacket::new(yaw, pitch, on_ground, false);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundMovePlayerRotPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send chunk batch received acknowledgement
    pub async fn send_chunk_batch_received(&self, chunks_per_tick: f32) -> Result<(), JavaProtocolError> {
        let packet = ServerboundChunkBatchReceivedPacket::new(chunks_per_tick);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundChunkBatchReceivedPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send accept code of conduct response
    ///
    /// Used by JavaCodeOfConductTranslator to acknowledge acceptance of
    /// the server's code of conduct. This is a configuration-phase packet.
    ///
    /// Ported from: GeyserSession.sendDownstreamConfigurationPacket(ServerboundAcceptCodeOfConductPacket.INSTANCE)
    pub async fn send_accept_code_of_conduct(&self) -> Result<(), JavaProtocolError> {
        let mut buf = BytesMut::new();
        ServerboundAcceptCodeOfConductPacket::INSTANCE.encode(&mut buf);
        let raw = RawPacket::new(ServerboundAcceptCodeOfConductPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send custom payload (plugin message)
    ///
    /// Used for brand identification, mod channels, etc.
    pub async fn send_custom_payload(&self, channel: String, data: Vec<u8>) -> Result<(), JavaProtocolError> {
        let packet = ServerboundCustomPayloadPacket::new(channel, data);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundCustomPayloadPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send resource pack response
    ///
    /// Used to respond to server resource pack requests
    pub async fn send_resource_pack_response(&self, pack_id: uuid::Uuid, status: ResourcePackResponseStatus) -> Result<(), JavaProtocolError> {
        let packet = ServerboundResourcePackResponsePacket::new(pack_id, status);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundResourcePackResponsePacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send player action (digging, item drop, etc.)
    pub async fn send_player_action(&self, status: PlayerActionStatus, x: i32, y: i32, z: i32, face: Direction, sequence: i32) -> Result<(), JavaProtocolError> {
        let packet = ServerboundPlayerActionPacket::new(status, x, y, z, face, sequence);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundPlayerActionPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send interact packet (interact with entity)
    pub async fn send_interact(&self, entity_id: i32, hand: Hand, sneaking: bool) -> Result<(), JavaProtocolError> {
        let packet = ServerboundInteractPacket::interact(entity_id, hand, sneaking);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundInteractPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send attack packet (attack entity)
    pub async fn send_attack(&self, entity_id: i32, sneaking: bool) -> Result<(), JavaProtocolError> {
        let packet = ServerboundInteractPacket::attack(entity_id, sneaking);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundInteractPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send container close
    pub async fn send_container_close(&self, container_id: i32) -> Result<(), JavaProtocolError> {
        let packet = ServerboundContainerClosePacket::new(container_id);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundContainerClosePacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send player command (sneak, sprint, etc.)
    pub async fn send_player_command(&self, entity_id: i32, action: PlayerState) -> Result<(), JavaProtocolError> {
        let packet = ServerboundPlayerCommandPacket::new(entity_id, action);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundPlayerCommandPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send player abilities (flying state)
    pub async fn send_player_abilities(&self, flying: bool) -> Result<(), JavaProtocolError> {
        let packet = ServerboundPlayerAbilitiesPacket::new(flying);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundPlayerAbilitiesPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }

    /// Send set carried item (hotbar selection)
    pub async fn send_set_carried_item(&self, slot: i16) -> Result<(), JavaProtocolError> {
        let packet = ServerboundSetCarriedItemPacket::new(slot);
        let mut buf = BytesMut::new();
        packet.encode(&mut buf);
        let raw = RawPacket::new(ServerboundSetCarriedItemPacket::PACKET_ID, buf.freeze());
        self.send_packet(&raw).await
    }
}
