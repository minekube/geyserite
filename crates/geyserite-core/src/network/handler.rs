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

use bedrockrs_proto::v786::{GamePackets, packets::*, enums::{PacketCompressionAlgorithm, PlayStatus, ResourcePackResponse}};
use tracing::{debug, info, warn};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::translator::protocol::bedrock::{
    BedrockAnimateTranslator,
    BedrockCommandRequestTranslator,
    BedrockEmoteListTranslator,
    BedrockPacketViolationWarningTranslator,
    BedrockRequestChunkRadiusTranslator,
    BedrockRespawnTranslator,
    BedrockShowCreditsTranslator,
    BedrockTextTranslator,
};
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
        let response = NetworkSettingsPacket {
            compression_threshold: 512,
            compression_algorithm: PacketCompressionAlgorithm::ZLib,
            client_throttle_enabled: false,
            client_throttle_threshold: 0,
            client_throttle_scalar: 0.0,
        };
        self.session.send_upstream_packet(GamePackets::NetworkSettings(response));

        self.network_settings_requested = true;
        self.state = LoginState::WaitingForLogin;

        info!("Network settings negotiated for protocol v{}", protocol_version);
        PacketResult::Handled
    }

    /// Handle Login packet
    ///
    /// Based on UpstreamPacketHandler.handle(LoginPacket)
    async fn handle_login(&mut self, packet: LoginPacket) -> PacketResult {
        use crate::auth::{parse_login_chain, parse_client_data};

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

        debug!("Login packet received, protocol: {}", packet.client_network_version);

        // Parse the JWT identity chain from connection_request
        let auth_chain = match parse_login_chain(&packet.connection_request) {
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

        // Store auth and client data in session
        self.session.set_auth_chain_data(auth_chain);
        self.session.set_client_data(client_data);

        // TODO: Validate Xbox authentication if online mode is enabled
        // TODO: Check if player is already connected (by username or XUID)
        // TODO: Fire SessionInitializeEvent

        // Send PlayStatus LOGIN_SUCCESS
        let play_status = PlayStatusPacket {
            status: PlayStatus::LoginSuccess,
        };
        self.session.send_upstream_packet(GamePackets::PlayStatus(play_status));

        // Send ResourcePacksInfo (empty for now - no resource packs)
        let resource_packs_info = ResourcePacksInfoPacket {
            resource_pack_required: false,
            has_addon_packs: false,
            has_scripts: false,
            world_template_uuid: uuid::Uuid::nil(),
            world_template_version: String::new(),
            resource_packs: Vec::new(),
        };
        self.session.send_upstream_packet(GamePackets::ResourcePacksInfo(resource_packs_info));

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

                // TODO: Initiate connection to Java server
                // In full Geyser, this is where we'd connect to the
                // Java server and start the login flow there
            }
            ResourcePackResponse::DownloadingFinished => {
                // Client has all packs, send stack packet
                debug!("Client finished downloading, sending stack");

                use bedrockrs_proto::v786::types::{BaseGameVersion, Experiments};
                let stack_packet = ResourcePackStackPacket {
                    texture_pack_required: false,
                    addon_list: Vec::new(),
                    texture_pack_list: Vec::new(),
                    base_game_version: BaseGameVersion("*".to_string()),
                    experiments: Experiments {
                        experiments: Vec::new(),
                        ever_toggled: false,
                    },
                    include_editor_packs: false,
                };
                self.session.send_upstream_packet(GamePackets::ResourcePackStack(stack_packet));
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
            use bedrockrs_proto::v786::packets::{SetTitlePacket, TitleType};

            let title_packet = SetTitlePacket {
                title_type: TitleType::Actionbar,
                title_text: "Please wait...".to_string(),
                fade_in_time: 0,
                stay_time: 2, // 2 ticks
                fade_out_time: 0,
                xuid: String::new(),
                platform_online_id: String::new(),
                filtered_title_text: String::new(),
            };
            self.session.send_upstream_packet(GamePackets::SetTitle(title_packet));
            debug!("Player moving during login, showing please wait message");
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
        // Dispatch to appropriate translator based on packet type
        // TODO: Use a proper translator registry instead of manual matching
        match packet {
            GamePackets::Text(pkt) => {
                BedrockTextTranslator.translate(&self.session, pkt);
            }
            GamePackets::CommandRequest(pkt) => {
                BedrockCommandRequestTranslator.translate(&self.session, pkt);
            }
            GamePackets::RequestChunkRadius(pkt) => {
                BedrockRequestChunkRadiusTranslator.translate(&self.session, pkt);
            }
            GamePackets::PacketViolationWarning(pkt) => {
                BedrockPacketViolationWarningTranslator.translate(&self.session, pkt);
            }
            GamePackets::Respawn(pkt) => {
                BedrockRespawnTranslator.translate(&self.session, pkt);
            }
            GamePackets::ShowCredits(pkt) => {
                BedrockShowCreditsTranslator.translate(&self.session, pkt);
            }
            GamePackets::EmoteList(pkt) => {
                BedrockEmoteListTranslator.translate(&self.session, pkt);
            }
            GamePackets::Animate(pkt) => {
                BedrockAnimateTranslator.translate(&self.session, pkt);
            }
            _ => {
                // Unhandled packet type
                debug!("Unhandled Bedrock packet: {:?}", std::any::type_name_of_val(&packet));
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
