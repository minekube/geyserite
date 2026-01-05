//! Upstream packet handler - handles packets from Bedrock clients
//!
//! Ported from: org/geysermc/geyser/network/UpstreamPacketHandler.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/UpstreamPacketHandler.java
//!
//! This module handles the login flow:
//! 1. RequestNetworkSettings → NetworkSettings (compression negotiation)
//! 2. Login → PlayStatus (authentication)
//! 3. ResourcePackClientResponse → ResourcePackStack (resource pack handling)
//! 4. Eventually connects to Java server

use std::sync::Arc;

use bedrockrs_proto::v786::{GamePackets, packets::*};
use tracing::{debug, info, warn};

use crate::session::GeyserSession;
use super::protocol::{is_supported, all_supported_versions, DEFAULT_BEDROCK_PROTOCOL};

/// Result of handling a packet
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PacketResult {
    /// Packet was handled successfully
    Handled,
    /// Packet was not handled (unknown or unexpected)
    Unhandled,
    /// Session should be disconnected
    Disconnect,
}

/// Login state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginState {
    /// Waiting for RequestNetworkSettings packet
    WaitingForNetworkSettings,
    /// Sent NetworkSettings, waiting for Login packet
    WaitingForLogin,
    /// Sent PlayStatus, waiting for ResourcePackClientResponse
    WaitingForResourcePackResponse,
    /// Resource packs complete, ready to spawn
    ResourcePacksComplete,
    /// Login complete, playing
    Playing,
}

/// Handles packets from a Bedrock client during login and gameplay
///
/// Based on Java's UpstreamPacketHandler class.
/// Manages the login state machine and dispatches packets to translators.
pub struct PacketHandler {
    /// The session this handler is for
    session: Arc<GeyserSession>,
    /// Current login state
    state: LoginState,
    /// Whether network settings have been requested
    network_settings_requested: bool,
    /// Whether login packet was received
    received_login: bool,
}

impl PacketHandler {
    /// Create a new packet handler for a session
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self {
            session,
            state: LoginState::WaitingForNetworkSettings,
            network_settings_requested: false,
            received_login: false,
        }
    }

    /// Handle a received packet
    ///
    /// Based on the various handle() methods in Java UpstreamPacketHandler
    pub async fn handle_packet(&mut self, packet: GamePackets) -> PacketResult {
        match packet {
            GamePackets::RequestNetworkSettings(pkt) => {
                self.handle_request_network_settings(pkt).await
            }
            GamePackets::Login(pkt) => {
                self.handle_login(pkt).await
            }
            GamePackets::ResourcePackClientResponse(pkt) => {
                self.handle_resource_pack_response(pkt).await
            }
            GamePackets::ClientToServerHandshake(pkt) => {
                self.handle_client_handshake(pkt).await
            }
            GamePackets::PlayerAuthInput(pkt) => {
                self.handle_player_auth_input(pkt).await
            }
            GamePackets::SetLocalPlayerAsInitialized(pkt) => {
                self.handle_player_initialized(pkt).await
            }
            _ => {
                // For other packets, route to translators when playing
                if self.state == LoginState::Playing {
                    self.translate_packet(packet).await
                } else {
                    debug!("Received packet in non-playing state: {:?}",
                           std::any::type_name_of_val(&packet));
                    PacketResult::Handled
                }
            }
        }
    }

    /// Handle RequestNetworkSettings packet
    ///
    /// Based on UpstreamPacketHandler.handle(RequestNetworkSettingsPacket)
    /// This is the first packet sent by modern Bedrock clients (1.19.30+)
    async fn handle_request_network_settings(&mut self, packet: RequestNetworkSettingsPacket) -> PacketResult {
        let protocol_version = packet.client_network_version;

        // Check if protocol version is supported
        if !is_supported(protocol_version) {
            let supported = all_supported_versions();
            if protocol_version > DEFAULT_BEDROCK_PROTOCOL {
                warn!("Client protocol {} too new, supported: {}", protocol_version, supported);
                self.session.close("Your Minecraft version is too new. Please use a supported version.").await;
            } else {
                warn!("Client protocol {} too old, supported: {}", protocol_version, supported);
                self.session.close("Your Minecraft version is too old. Please update to a supported version.").await;
            }
            return PacketResult::Disconnect;
        }

        debug!("Client requesting network settings for protocol {}", protocol_version);

        // Send NetworkSettings response
        // TODO: Actually send the packet when we have proper packet sending
        // let response = NetworkSettingsPacket {
        //     compression_threshold: 512,
        //     compression_algorithm: PacketCompressionAlgorithm::Zlib,
        //     client_throttle_enabled: false,
        //     client_throttle_threshold: 0,
        //     client_throttle_scalar: 0.0,
        // };
        // self.session.send_upstream_packet(&response).await;

        self.network_settings_requested = true;
        self.state = LoginState::WaitingForLogin;

        info!("Network settings negotiated for protocol v{}", protocol_version);
        PacketResult::Handled
    }

    /// Handle Login packet
    ///
    /// Based on UpstreamPacketHandler.handle(LoginPacket)
    async fn handle_login(&mut self, packet: LoginPacket) -> PacketResult {
        // Check that network settings were requested first
        if !self.network_settings_requested {
            warn!("Received login without network settings request");
            self.session.close("Protocol error: login before network settings").await;
            return PacketResult::Disconnect;
        }

        // Check for duplicate login
        if self.received_login {
            warn!("Received duplicate login packet");
            self.session.close("Protocol error: duplicate login").await;
            return PacketResult::Disconnect;
        }
        self.received_login = true;

        // TODO: Parse client data from login packet (identity chain, client data)
        // This involves JWT parsing and validation
        // LoginEncryptionUtils.encryptPlayerConnection(session, loginPacket);

        // For now, extract basic info
        debug!("Login packet received, protocol: {}", packet.client_network_version);

        // TODO: Validate Xbox authentication if online mode
        // TODO: Check if player is already connected
        // TODO: Fire SessionInitializeEvent

        // Send PlayStatus LOGIN_SUCCESS
        // TODO: Actually send packet
        // let play_status = PlayStatusPacket {
        //     status: PlayStatus::LoginSuccess,
        // };
        // self.session.send_upstream_packet(&play_status).await;

        // Send ResourcePacksInfo
        // TODO: Load and send resource pack info
        // let resource_packs_info = ResourcePacksInfoPacket { ... };
        // self.session.send_upstream_packet(&resource_packs_info).await;

        self.state = LoginState::WaitingForResourcePackResponse;

        info!("Login accepted, waiting for resource pack response");
        PacketResult::Handled
    }

    /// Handle ResourcePackClientResponse packet
    ///
    /// Based on UpstreamPacketHandler.handle(ResourcePackClientResponsePacket)
    async fn handle_resource_pack_response(&mut self, packet: ResourcePackClientResponsePacket) -> PacketResult {
        use bedrockrs_proto::v786::enums::ResourcePackResponse;

        debug!("Resource pack response: {:?}", packet.response);

        match packet.response {
            ResourcePackResponse::ResourcePackStackFinished => {
                // Resource packs downloaded, proceed to spawn
                self.state = LoginState::ResourcePacksComplete;

                // TODO: Start Java server connection
                // TODO: Send StartGame packet
                // session.connect();

                info!("Resource packs complete, ready to spawn player");

                // Transition to playing state
                self.state = LoginState::Playing;
            }
            ResourcePackResponse::DownloadingFinished => {
                // Client has all packs, send stack packet
                // TODO: Send ResourcePackStackPacket
                debug!("Client finished downloading, sending stack");
            }
            ResourcePackResponse::Downloading => {
                // Client is downloading packs
                debug!("Client downloading packs");
            }
            ResourcePackResponse::Cancel => {
                warn!("Client cancelled resource packs");
                self.session.close("Resource packs are required").await;
                return PacketResult::Disconnect;
            }
        }

        PacketResult::Handled
    }

    /// Handle ClientToServerHandshake packet
    ///
    /// Based on handling in Java - this completes encryption handshake
    async fn handle_client_handshake(&mut self, _packet: ClientToServerHandshakePacket) -> PacketResult {
        debug!("Client handshake received");
        // Encryption handshake complete
        // In Java this triggers sending the resource pack info
        PacketResult::Handled
    }

    /// Handle PlayerAuthInput packet
    ///
    /// Based on UpstreamPacketHandler.handle(PlayerAuthInputPacket)
    async fn handle_player_auth_input(&mut self, packet: PlayerAuthInputPacket) -> PacketResult {
        // This is sent during login if player moves while logging in
        // Show "Please wait" message
        if self.session.is_logging_in() {
            // TODO: Send SetTitlePacket with "Please wait" message
            debug!("Player moving during login");
        }

        // Route to translator for movement handling
        self.translate_packet(GamePackets::PlayerAuthInput(packet)).await
    }

    /// Handle SetLocalPlayerAsInitialized packet
    ///
    /// This is sent when the client is ready to receive world data
    async fn handle_player_initialized(&mut self, _packet: SetLocalPlayerAsInitializedPacket) -> PacketResult {
        if !self.session.is_spawned() {
            info!("Player initialized and ready");
            self.session.set_spawned(true);
        }
        PacketResult::Handled
    }

    /// Route a packet to the appropriate translator
    ///
    /// Based on translateAndDefault() in Java
    async fn translate_packet(&mut self, packet: GamePackets) -> PacketResult {
        // TODO: Look up translator in registry and dispatch
        // Registries.BEDROCK_PACKET_TRANSLATORS.translate(packet.getClass(), packet, session, false);

        debug!("Would translate packet: {:?}", std::any::type_name_of_val(&packet));
        PacketResult::Handled
    }

    /// Get current login state
    pub fn state(&self) -> LoginState {
        self.state
    }

    /// Check if fully logged in and playing
    pub fn is_playing(&self) -> bool {
        self.state == LoginState::Playing
    }
}
