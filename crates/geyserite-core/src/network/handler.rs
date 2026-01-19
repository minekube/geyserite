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

use bytes::Bytes;
use tracing::{debug, info, warn};

use bedrock_protocol_rs::packet::{
    // Login packets
    RequestNetworkSettingsPacket, NetworkSettingsPacket, PacketCompressionAlgorithm,
    LoginPacket, PlayStatusPacket, PlayStatus,
    ResourcePacksInfoPacket, ResourcePackClientResponsePacket, ResourcePackResponse,
    ResourcePackStackPacket,
    ClientToServerHandshakePacket, SetLocalPlayerAsInitializedPacket,
    // Game packets
    TextPacket, CommandRequestPacket, RequestChunkRadiusPacket,
    PacketViolationWarningPacket, RespawnPacket, ShowCreditsPacket,
    EmoteListPacket, AnimatePacket, PlayerAuthInputPacket, SetTitlePacket, TitleType,
    PositionTrackingDBClientRequestPacket,
    // Traits
    VersionedPacket,
};

use crate::geyser::Geyser;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::translator::protocol::bedrock::{
    BedrockAnimateTranslator,
    BedrockCommandRequestTranslator,
    BedrockEmoteListTranslator,
    BedrockPacketViolationWarningTranslator,
    BedrockPositionTrackingDbClientRequestTranslator,
    BedrockRequestChunkRadiusTranslator,
    BedrockRespawnTranslator,
    BedrockShowCreditsTranslator,
    BedrockTextTranslator,
};
use super::protocol::{is_supported, all_supported_versions, DEFAULT_BEDROCK_PROTOCOL};

/// Packet IDs for quick matching
mod packet_ids {
    pub const LOGIN: u32 = 1;
    pub const CLIENT_TO_SERVER_HANDSHAKE: u32 = 4;
    pub const RESOURCE_PACK_CLIENT_RESPONSE: u32 = 8;
    pub const TEXT: u32 = 9;
    pub const ANIMATE: u32 = 44;
    pub const RESPAWN: u32 = 45;
    pub const REQUEST_CHUNK_RADIUS: u32 = 69;
    pub const SHOW_CREDITS: u32 = 75;
    pub const COMMAND_REQUEST: u32 = 77;
    pub const SET_LOCAL_PLAYER_AS_INITIALIZED: u32 = 113;
    pub const PLAYER_AUTH_INPUT: u32 = 144;
    pub const EMOTE_LIST: u32 = 152;
    pub const PACKET_VIOLATION_WARNING: u32 = 156;
    pub const POSITION_TRACKING_DB_CLIENT_REQUEST: u32 = 154;
    pub const REQUEST_NETWORK_SETTINGS: u32 = 193;
}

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
    /// Protocol version being used
    protocol_version: i32,
}

impl PacketHandler {
    /// Create a new packet handler for a session
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self {
            session,
            state: LoginState::WaitingForNetworkSettings,
            network_settings_requested: false,
            received_login: false,
            protocol_version: DEFAULT_BEDROCK_PROTOCOL,
        }
    }

    /// Handle a raw packet by ID and data
    ///
    /// This deserializes packets by their ID and dispatches to the appropriate handler.
    pub async fn handle_packet_raw(&mut self, packet_id: u32, mut data: Bytes) -> PacketResult {
        match packet_id {
            packet_ids::REQUEST_NETWORK_SETTINGS => {
                match RequestNetworkSettingsPacket::deserialize(&mut data, self.protocol_version) {
                    Ok(pkt) => self.handle_request_network_settings(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize RequestNetworkSettings: {:?}", e);
                        PacketResult::Disconnect
                    }
                }
            }
            packet_ids::LOGIN => {
                match LoginPacket::deserialize(&mut data, self.protocol_version) {
                    Ok(pkt) => self.handle_login(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize Login: {:?}", e);
                        PacketResult::Disconnect
                    }
                }
            }
            packet_ids::RESOURCE_PACK_CLIENT_RESPONSE => {
                match ResourcePackClientResponsePacket::deserialize(&mut data, self.protocol_version) {
                    Ok(pkt) => self.handle_resource_pack_response(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize ResourcePackClientResponse: {:?}", e);
                        PacketResult::Disconnect
                    }
                }
            }
            packet_ids::CLIENT_TO_SERVER_HANDSHAKE => {
                match ClientToServerHandshakePacket::deserialize(&mut data, self.protocol_version) {
                    Ok(pkt) => self.handle_client_handshake(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize ClientToServerHandshake: {:?}", e);
                        PacketResult::Handled
                    }
                }
            }
            packet_ids::PLAYER_AUTH_INPUT => {
                match PlayerAuthInputPacket::deserialize(&mut data, self.protocol_version) {
                    Ok(pkt) => self.handle_player_auth_input(pkt).await,
                    Err(e) => {
                        debug!("Failed to deserialize PlayerAuthInput: {:?}", e);
                        PacketResult::Handled
                    }
                }
            }
            packet_ids::SET_LOCAL_PLAYER_AS_INITIALIZED => {
                match SetLocalPlayerAsInitializedPacket::deserialize(&mut data, self.protocol_version) {
                    Ok(pkt) => self.handle_player_initialized(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize SetLocalPlayerAsInitialized: {:?}", e);
                        PacketResult::Handled
                    }
                }
            }
            _ => {
                // For other packets, route to translators when playing
                if self.state == LoginState::Playing {
                    self.translate_packet_raw(packet_id, data).await
                } else {
                    debug!("Received packet {} in non-playing state", packet_id);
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
        let protocol_version = packet.protocol_version;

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

        // Store the protocol version
        self.protocol_version = protocol_version;

        debug!("Client requesting network settings for protocol {}", protocol_version);

        // Send NetworkSettings response
        let response = NetworkSettingsPacket {
            compression_threshold: 512,
            compression_algorithm: PacketCompressionAlgorithm::ZLib,
            client_throttle_enabled: false,
            client_throttle_threshold: 0,
            client_throttle_scalar: 0.0,
        };
        self.session.send_packet(&response);

        self.network_settings_requested = true;
        self.state = LoginState::WaitingForLogin;

        info!("Network settings negotiated for protocol v{}", protocol_version);
        PacketResult::Handled
    }

    /// Handle Login packet
    ///
    /// Based on UpstreamPacketHandler.handle(LoginPacket)
    async fn handle_login(&mut self, packet: LoginPacket) -> PacketResult {
        use crate::auth::{parse_login_chain, parse_client_data, verify_jwt_chain};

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

        debug!("Login packet received, protocol: {}", packet.protocol_version);

        // Parse the JWT identity chain from auth_chain_data
        let auth_chain = match parse_login_chain(&packet.auth_chain_data) {
            Ok(chain) => chain,
            Err(e) => {
                warn!("Failed to parse login chain: {}", e);
                self.session.close("Authentication error: invalid login data").await;
                return PacketResult::Disconnect;
            }
        };

        // Parse client data (device info, skin)
        let client_data = match parse_client_data(&auth_chain.client_data_jwt) {
            Ok(data) => data,
            Err(e) => {
                warn!("Failed to parse client data: {}", e);
                self.session.close("Authentication error: invalid client data").await;
                return PacketResult::Disconnect;
            }
        };

        // Log player info
        info!(
            "Player login: {} (XUID: {}, UUID: {}, Xbox auth: {}, Device: {})",
            auth_chain.identity.display_name,
            auth_chain.identity.xuid,
            auth_chain.identity.uuid,
            auth_chain.xbox_authed,
            client_data.device_os.display_name()
        );

        // Online mode check: require valid Xbox Live authentication
        // Get auth_type from config to determine if Xbox Live auth is required
        let validate_bedrock_login = Geyser::try_instance()
            .map(|g| g.config().remote.auth_type.requires_xbox_auth())
            .unwrap_or(false);

        if validate_bedrock_login {
            // Perform full cryptographic chain verification using ECDSA P-384
            // This verifies that:
            // 1. The first JWT is signed by Mojang's root public key
            // 2. Each subsequent JWT is signed by the public key from the previous JWT
            // 3. The chain contains a certificateAuthority marker (Xbox Live authenticated)
            match verify_jwt_chain(&auth_chain.chain) {
                Ok(true) => {
                    debug!(
                        "Player {} authenticated via Xbox Live (chain verified)",
                        auth_chain.identity.display_name
                    );
                }
                Ok(false) => {
                    warn!(
                        "Player {} rejected: Xbox Live authentication required (chain valid but no certificateAuthority)",
                        auth_chain.identity.display_name
                    );
                    self.session.close("disconnectionScreen.notAuthenticated").await;
                    return PacketResult::Disconnect;
                }
                Err(e) => {
                    warn!(
                        "Player {} rejected: JWT chain verification failed: {}",
                        auth_chain.identity.display_name,
                        e
                    );
                    self.session.close("disconnectionScreen.notAuthenticated").await;
                    return PacketResult::Disconnect;
                }
            }
        } else if !auth_chain.xbox_authed {
            // Offline mode: just log that the player isn't Xbox authenticated
            debug!(
                "Player {} connecting without Xbox Live authentication (offline mode)",
                auth_chain.identity.display_name
            );
        }

        // Store auth and client data in session
        self.session.set_auth_chain_data(auth_chain.clone());
        self.session.set_client_data(client_data.clone());

        // Process player skin via SkinManager
        // This converts the Bedrock skin and optionally uploads it via WebSocket
        if let Some(geyser) = Geyser::try_instance() {
            let skin_manager = geyser.skin_manager().read();
            // Join the chain JWTs into a single string
            let chain_str = auth_chain.chain.join(".");
            let success = skin_manager.handle_player_join(
                auth_chain.identity.uuid,
                &auth_chain.identity.display_name,
                &client_data,
                Some(chain_str),
                Some(auth_chain.client_data_jwt.clone()),
                None, // Original client data JSON not available here
            );
            tracing::debug!(
                "Processed skin for player {}: success={}",
                auth_chain.identity.display_name,
                success
            );
        }

        // Send PlayStatus LOGIN_SUCCESS
        let play_status = PlayStatusPacket {
            status: PlayStatus::LoginSuccess,
        };
        self.session.send_packet(&play_status);

        // Send ResourcePacksInfo (empty - resource pack support not included)
        let resource_packs_info = ResourcePacksInfoPacket {
            forced_to_accept: false,
            has_addon_packs: false,
            scripting_enabled: false,
            forcing_server_packs_enabled: false,
            behavior_pack_infos: Vec::new(),
            resource_pack_infos: Vec::new(),
            world_template_id: uuid::Uuid::nil(),
            world_template_version: String::new(),
            vibrant_visuals_force_disabled: false,
        };
        self.session.send_packet(&resource_packs_info);

        self.state = LoginState::WaitingForResourcePackResponse;

        info!("Login accepted, waiting for resource pack response");
        PacketResult::Handled
    }

    /// Handle ResourcePackClientResponse packet
    ///
    /// Based on UpstreamPacketHandler.handle(ResourcePackClientResponsePacket)
    async fn handle_resource_pack_response(&mut self, packet: ResourcePackClientResponsePacket) -> PacketResult {
        debug!("Resource pack response: {:?}", packet.response);

        match packet.response {
            ResourcePackResponse::ResourcePackStackFinished => {
                // Resource packs downloaded, proceed to spawn
                self.state = LoginState::ResourcePacksComplete;

                // Send StartGame packet to Bedrock client
                // This initializes the world and spawns the player
                self.session.connect();

                info!("Resource packs complete, sent StartGame packet");

                // Transition to playing state
                self.state = LoginState::Playing;
            }
            ResourcePackResponse::DownloadingFinished => {
                // Client has all packs, send stack packet
                debug!("Client finished downloading, sending stack");

                let stack_packet = ResourcePackStackPacket {
                    texture_pack_required: false,
                    behavior_packs: Vec::new(),
                    resource_packs: Vec::new(),
                    game_version: "*".to_string(),
                    experiments: Vec::new(),
                    experiments_previously_toggled: false,
                    include_editor_packs: false,
                };
                self.session.send_packet(&stack_packet);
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
    /// Based on handling in Java - this completes encryption handshake.
    /// The packet parameter is intentionally unused - the handshake is implicit
    /// and receiving this packet signals that the client has completed the
    /// encryption handshake. The packet contains no meaningful data to process.
    async fn handle_client_handshake(&mut self, _: ClientToServerHandshakePacket) -> PacketResult {
        debug!("Client handshake received");
        // Encryption handshake complete
        // In Java this triggers sending the resource pack info
        PacketResult::Handled
    }

    /// Handle PlayerAuthInput packet during login phase
    ///
    /// Based on UpstreamPacketHandler.handle(PlayerAuthInputPacket).
    ///
    /// During the login phase, movement inputs are ignored and a "Please wait"
    /// message is shown. The packet parameter is intentionally unused in this
    /// login-phase handler - full movement translation (which uses packet.motion,
    /// packet.position, etc.) happens via the PlayerAuthInput translator after
    /// spawn is complete.
    async fn handle_player_auth_input(&mut self, _: PlayerAuthInputPacket) -> PacketResult {
        // This is sent during login if player moves while logging in
        // Show "Please wait" message
        if self.session.is_logging_in() {
            let title_packet = SetTitlePacket {
                title_type: TitleType::Actionbar,
                text: "Please wait...".to_string(),
                fade_in_time: 0,
                stay_time: 2, // 2 ticks
                fade_out_time: 0,
                xuid: String::new(),
                platform_online_id: String::new(),
                filtered_title_text: String::new(),
            };
            self.session.send_packet(&title_packet);
            debug!("Player moving during login, showing please wait message");
        }

        PacketResult::Handled
    }

    /// Handle SetLocalPlayerAsInitialized packet
    ///
    /// This is sent when the client is ready to receive world data.
    /// The packet parameter is intentionally unused - receiving the packet
    /// itself signals that the client has finished initialization and is
    /// ready to play. The packet contains only a runtime entity ID which
    /// is not needed for this handler.
    async fn handle_player_initialized(&mut self, _: SetLocalPlayerAsInitializedPacket) -> PacketResult {
        if !self.session.is_spawned() {
            info!("Player initialized and ready");
            self.session.set_spawned(true);
        }
        PacketResult::Handled
    }

    /// Route a raw packet to the appropriate translator
    ///
    /// Based on translateAndDefault() in Java
    async fn translate_packet_raw(&self, packet_id: u32, mut data: Bytes) -> PacketResult {
        match packet_id {
            packet_ids::TEXT => {
                if let Ok(pkt) = TextPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockTextTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::COMMAND_REQUEST => {
                if let Ok(pkt) = CommandRequestPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockCommandRequestTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::REQUEST_CHUNK_RADIUS => {
                if let Ok(pkt) = RequestChunkRadiusPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockRequestChunkRadiusTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::PACKET_VIOLATION_WARNING => {
                if let Ok(pkt) = PacketViolationWarningPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockPacketViolationWarningTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::RESPAWN => {
                if let Ok(pkt) = RespawnPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockRespawnTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::SHOW_CREDITS => {
                if let Ok(pkt) = ShowCreditsPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockShowCreditsTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::EMOTE_LIST => {
                if let Ok(pkt) = EmoteListPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockEmoteListTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::ANIMATE => {
                if let Ok(pkt) = AnimatePacket::deserialize(&mut data, self.protocol_version) {
                    BedrockAnimateTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::POSITION_TRACKING_DB_CLIENT_REQUEST => {
                if let Ok(pkt) = PositionTrackingDBClientRequestPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockPositionTrackingDbClientRequestTranslator.translate(&self.session, pkt);
                }
            }
            _ => {
                // Unhandled packet type
                debug!("Unhandled Bedrock packet ID: {}", packet_id);
            }
        }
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
