//! Downstream session - wrapper around the Java server connection
//!
//! Ported from: org/geysermc/geyser/session/DownstreamSession.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/DownstreamSession.java
//!
//! This module wraps the Java protocol client connection and provides
//! a high-level interface for sending packets to the Java server.

use std::net::SocketAddr;
use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use geyserite_protocol_java::{JavaClient, JavaProtocolError, ProtocolState};
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::serverbound::{
    ServerboundKeepAlivePacket, ServerboundPongPacket, ServerboundChatPacket,
    ServerboundChatCommandPacket, ServerboundClientCommandPacket, ServerboundSwingPacket,
    ServerboundClientInformationPacket, ClientCommand, Hand,
    ServerboundCookieResponsePacket, ServerboundAcceptTeleportationPacket,
    ServerboundMovePlayerPosPacket, ServerboundMovePlayerPosRotPacket,
    ServerboundMovePlayerRotPacket, ServerboundChunkBatchReceivedPacket,
};
use tokio::sync::Mutex;
use tracing::{debug, info};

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
}

impl DownstreamSession {
    /// Create a new DownstreamSession by connecting to a Java server
    ///
    /// Based on Java's DownstreamSession constructor and connectDownstream() logic.
    pub async fn connect(address: SocketAddr) -> Result<Self, JavaProtocolError> {
        info!("Connecting to Java server at {}", address);

        let mut client = JavaClient::new(address);
        client.connect().await?;

        debug!("Connected to Java server at {}", address);

        Ok(Self {
            client: Arc::new(Mutex::new(client)),
            address,
        })
    }

    /// Send a raw packet to the Java server
    ///
    /// Based on DownstreamSession.sendPacket() in Java
    pub async fn send_packet(&self, packet: &RawPacket) -> Result<(), JavaProtocolError> {
        let client = self.client.lock().await;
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
    pub async fn set_state(&self, state: ProtocolState) {
        let mut client = self.client.lock().await;
        client.set_state(state);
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
}
