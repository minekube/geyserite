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

use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use tracing::{debug, info, warn};

use geyserite_api::event::bedrock::{SessionInitializeEvent, SessionLoginEvent};
use bedrock_protocol_rs::packet::{
    AnimatePacket,
    BlockEntityDataPacket,
    BlockPickRequestPacket,
    BookEditPacket,
    ClientToServerHandshakePacket,
    ServerToClientHandshakePacket,
    CommandBlockUpdatePacket,
    CommandRequestPacket,
    ContainerClosePacket,
    EmotePacket,
    EntityEventPacket,
    EntityPickRequestPacket,
    FilterTextPacket,
    InteractPacket,
    InventoryTransactionPacket,
    ItemStackRequestPacket,
    LecternUpdatePacket,
    LevelSoundEventPacket,
    LoginPacket,
    MobEquipmentPacket,
    ModalFormResponsePacket,
    NetworkSettingsPacket,
    NetworkStackLatencyPacket,
    PacketCompressionAlgorithm,
    PacketViolationWarningPacket,
    PlayStatus,
    PlayStatusPacket,
    PlayerActionPacket,
    PlayerAuthInputPacket,
    PositionTrackingDBClientRequestPacket,
    RequestChunkRadiusPacket,
    // Login packets
    RequestNetworkSettingsPacket,
    ResourcePackChunkDataPacket,
    ResourcePackChunkRequestPacket,
    ResourcePackClientResponsePacket,
    ResourcePackDataInfoPacket,
    ResourcePackResponse,
    ResourcePackStackPacket,
    ResourcePackType,
    ResourcePacksInfoPacket,
    RespawnPacket,
    ServerSettingsRequestPacket,
    SetDefaultGameTypePacket,
    SetDifficultyPacket,
    SetLocalPlayerAsInitializedPacket,
    SetPlayerGameTypePacket,
    SetPlayerInventoryOptionsPacket,
    SetTitlePacket,
    ShowCreditsPacket,
    StructureBlockUpdatePacket,
    StructureTemplateDataRequestPacket,
    // Game packets
    TextPacket,
    TitleType,
    ToggleCrafterSlotRequestPacket,
    // Traits
    VersionedPacket,
};

use super::protocol::{all_supported_versions, is_supported, DEFAULT_BEDROCK_PROTOCOL};
use crate::constants::GEYSER_DOWNLOAD_LOCATION;
use crate::geyser::Geyser;
use crate::geyser_impl::GeyserImpl;
use crate::event::r#type::SessionLoadResourcePacksEventImpl;
use crate::pack::CHUNK_SIZE;
use crate::inventory::InventoryHolderRef;
use crate::session::GeyserSession;
use crate::text::GeyserLocale;
use crate::util::VersionCheckUtils;
use crate::translator::protocol::bedrock::{
    BedrockAnimateTranslator, BedrockBlockEntityDataTranslator, BedrockBlockPickRequestTranslator,
    BedrockBookEditTranslator, BedrockCommandBlockUpdateTranslator, BedrockCommandRequestTranslator,
    BedrockContainerCloseTranslator, BedrockEmoteTranslator, BedrockEntityEventTranslator,
    BedrockEntityPickRequestTranslator,
    BedrockFilterTextTranslator, BedrockInteractTranslator, BedrockItemStackRequestTranslator,
    BedrockLecternUpdateTranslator, BedrockLevelSoundEventTranslator,
    BedrockModalFormResponseTranslator, BedrockNetworkStackLatencyTranslator,
    BedrockPacketViolationWarningTranslator, BedrockPlayerActionTranslator,
    BedrockPositionTrackingDbClientRequestTranslator, BedrockRequestChunkRadiusTranslator,
    BedrockRespawnTranslator, BedrockServerSettingsRequestTranslator,
    BedrockSetDefaultGameTypeTranslator, BedrockSetDifficultyTranslator,
    BedrockSetPlayerGameTypeTranslator, BedrockSetPlayerInventoryOptionsTranslator,
    BedrockShowCreditsTranslator, BedrockStructureBlockUpdateTranslator,
    BedrockStructureTemplateDataRequestTranslator, BedrockTextTranslator,
    BedrockToggleCrafterSlotRequestTranslator, InteractAction as GeyseriteInteractAction,
    ServerboundBlockEntityDataPacket, ServerboundBlockPickRequestPacket, ServerboundBookEditAction,
    ServerboundBookEditPacket, ServerboundCommandBlockUpdatePacket, ServerboundEntityPickRequestPacket,
    ServerboundFilterTextPacket, ServerboundInteractPacket, ServerboundLecternUpdatePacket,
    ServerboundStructureBlockUpdatePacket, ServerboundStructureTemplateDataRequestPacket,
    ServerboundToggleCrafterSlotRequestPacket,
};

/// FULL/UNKNOWN login claims are not safely discoverable without the complete
/// certificate/JWKS validation implementation, so they are fail-closed even if an operator
/// disables general Bedrock validation. Only an explicit SELF_SIGNED payload may use that
/// compatibility switch. GUEST payloads are rejected before this policy is reached.
/// Ported from: `LoginPacketHandler.setCorrectCodec`
fn unsupported_version(protocol: i32, supported: &str, latest_release: Option<i32>) -> String {
    // Too early to determine session locale
    let text = GeyserLocale::get_locale_string_log_args;
    if protocol < DEFAULT_BEDROCK_PROTOCOL {
        return text("geyser.network.outdated.client", &[supported]);
    }
    let mut message = text("geyser.network.outdated.server", &[supported]);
    // If the latest release matches this version, then let the user know.
    if latest_release == Some(protocol) {
        // Random note: don't make the disconnect message too long or Bedrock will cut it off on smaller screens
        message += "\n";
        message += &text("geyser.version.new.on_disconnect", &[GEYSER_DOWNLOAD_LOCATION]);
    }
    message
}

/// Looks the Java server up for every player, as its address can change while Geyser runs. IPv4 goes
/// first, as in Java.
async fn resolve_java_server(host: &str, port: u16) -> anyhow::Result<std::net::SocketAddr> {
    let addresses: Vec<_> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| anyhow::anyhow!("The address of the Java server cannot be resolved"))?
        .collect();
    addresses
        .iter()
        .find(|address| address.is_ipv4())
        .or(addresses.first())
        .copied()
        .ok_or_else(|| anyhow::anyhow!("The address of the Java server cannot be resolved"))
}

fn permits_unsigned_chain(auth_type: bedrock_protocol_rs::packet::AuthType, validate_bedrock_login: bool) -> bool {
    auth_type == bedrock_protocol_rs::packet::AuthType::SelfSigned && !validate_bedrock_login
}
use crate::translator::PacketTranslator;
use geyserite_api::pack::ResourcePackOptionType;
use geyserite_api::EventBus;

/// Packet IDs for quick matching
pub mod packet_ids {
    pub const LOGIN: u32 = 1;
    pub const CLIENT_TO_SERVER_HANDSHAKE: u32 = 4;
    pub const RESOURCE_PACK_CLIENT_RESPONSE: u32 = 8;
    pub const RESOURCE_PACK_CHUNK_REQUEST: u32 = 84;
    pub const TEXT: u32 = 9;
    pub const INVENTORY_TRANSACTION: u32 = 30;
    pub const BLOCK_PICK_REQUEST: u32 = 34;
    pub const ENTITY_PICK_REQUEST: u32 = 35;
    pub const MOB_EQUIPMENT: u32 = 31;
    pub const MOVE_PLAYER: u32 = 19;
    pub const PLAYER_ACTION: u32 = 36;
    pub const ANIMATE: u32 = 44;
    pub const RESPAWN: u32 = 45;
    pub const REQUEST_CHUNK_RADIUS: u32 = 69;
    pub const SHOW_CREDITS: u32 = 75;
    pub const COMMAND_REQUEST: u32 = 77;
    pub const COMMAND_BLOCK_UPDATE: u32 = 78;
    pub const STRUCTURE_BLOCK_UPDATE: u32 = 90;
    pub const BOOK_EDIT: u32 = 97;
    pub const SET_LOCAL_PLAYER_AS_INITIALIZED: u32 = 113;
    pub const PLAYER_AUTH_INPUT: u32 = 144;
    pub const EMOTE_LIST: u32 = 152;
    pub const STRUCTURE_TEMPLATE_DATA_REQUEST: u32 = 132;
    pub const PACKET_VIOLATION_WARNING: u32 = 156;
    pub const POSITION_TRACKING_DB_CLIENT_REQUEST: u32 = 154;

    // Additional dispatch IDs, verified against each packet's own
    // `VersionedPacket::packet_id()`/`PACKET_ID` const in bedrock-protocol-rs (NOT the
    // `packet_name()` debug table below, which is known-unreliable - see its doc comment).
    pub const INTERACT: u32 = 33;
    pub const BLOCK_ENTITY_DATA: u32 = 56;
    pub const CONTAINER_CLOSE: u32 = 47;
    pub const ENTITY_EVENT: u32 = 27;
    pub const SET_DIFFICULTY: u32 = 60;
    pub const SET_PLAYER_GAME_TYPE: u32 = 62;
    pub const SET_DEFAULT_GAME_TYPE: u32 = 105;
    pub const LECTERN_UPDATE: u32 = 104;
    pub const MODAL_FORM_RESPONSE: u32 = 101;
    pub const SERVER_SETTINGS_REQUEST: u32 = 102;
    pub const LEVEL_SOUND_EVENT: u32 = 123;
    pub const NETWORK_STACK_LATENCY: u32 = 115;
    pub const FILTER_TEXT: u32 = 163;
    pub const ITEM_STACK_REQUEST: u32 = 147;
    pub const EMOTE: u32 = 138;
    pub const TOGGLE_CRAFTER_SLOT_REQUEST: u32 = 306;
    pub const SET_PLAYER_INVENTORY_OPTIONS: u32 = 227;
    pub const REQUEST_NETWORK_SETTINGS: u32 = 193;

    /// Get human-readable packet name from ID for debugging
    pub fn packet_name(id: u32) -> &'static str {
        match id {
            0 => "Login (legacy)",
            1 => "Login",
            2 => "PlayStatus",
            3 => "ServerToClientHandshake",
            4 => "ClientToServerHandshake",
            5 => "Disconnect",
            6 => "ResourcePacksInfo",
            7 => "ResourcePackStack",
            8 => "ResourcePackClientResponse",
            9 => "Text",
            10 => "SetTime",
            11 => "StartGame",
            12 => "AddPlayer",
            13 => "AddEntity",
            14 => "RemoveEntity",
            15 => "AddItemEntity",
            16 => "AddHangingEntity",
            17 => "TakeItemEntity",
            18 => "MoveEntityAbsolute",
            19 => "MovePlayer",
            20 => "RiderJump",
            21 => "UpdateBlock",
            22 => "AddPainting",
            23 => "Explode",
            24 => "LevelSoundEvent1",
            25 => "LevelEvent",
            26 => "BlockEvent",
            27 => "EntityEvent",
            28 => "MobEffect",
            29 => "UpdateAttributes",
            30 => "InventoryTransaction",
            31 => "MobEquipment",
            32 => "MobArmorEquipment",
            33 => "Interact",
            34 => "BlockPickRequest",
            35 => "EntityPickRequest",
            36 => "PlayerAction",
            37 => "EntityFall",
            38 => "HurtArmor",
            39 => "SetEntityData",
            40 => "SetEntityMotion",
            41 => "SetEntityLink",
            42 => "SetHealth",
            43 => "SetSpawnPosition",
            44 => "Animate",
            45 => "Respawn",
            46 => "ContainerOpen",
            47 => "ContainerClose",
            48 => "PlayerHotbar",
            49 => "InventoryContent",
            50 => "InventorySlot",
            51 => "ContainerSetData",
            52 => "CraftingData",
            53 => "CraftingEvent",
            54 => "GuiDataPickItem",
            55 => "AdventureSettings",
            56 => "BlockEntityData",
            57 => "PlayerInput",
            58 => "LevelChunk",
            59 => "SetCommandsEnabled",
            60 => "SetDifficulty",
            61 => "ChangeDimension",
            62 => "SetPlayerGameType",
            63 => "PlayerList",
            64 => "SimpleEvent",
            65 => "Event",
            66 => "SpawnExperienceOrb",
            67 => "ClientboundMapItemData",
            68 => "MapInfoRequest",
            69 => "RequestChunkRadius",
            70 => "ChunkRadiusUpdated",
            71 => "ItemFrameDropItem",
            72 => "GameRulesChanged",
            73 => "Camera",
            74 => "BossEvent",
            75 => "ShowCredits",
            76 => "AvailableCommands",
            77 => "CommandRequest",
            78 => "CommandBlockUpdate",
            79 => "CommandOutput",
            80 => "UpdateTrade",
            81 => "UpdateEquip",
            82 => "ResourcePackDataInfo",
            83 => "ResourcePackChunkData",
            84 => "ResourcePackChunkRequest",
            85 => "Transfer",
            86 => "PlaySound",
            87 => "StopSound",
            88 => "SetTitle",
            89 => "AddBehaviorTree",
            90 => "StructureBlockUpdate",
            91 => "ShowStoreOffer",
            92 => "PurchaseReceipt",
            93 => "PlayerSkin",
            94 => "SubClientLogin",
            95 => "AutomationClientConnect",
            96 => "SetLastHurtBy",
            97 => "BookEdit",
            98 => "NpcRequest",
            99 => "PhotoTransfer",
            100 => "ModalFormRequest",
            101 => "ModalFormResponse",
            102 => "ServerSettingsRequest",
            103 => "ServerSettingsResponse",
            104 => "ShowProfile",
            105 => "SetDefaultGameType",
            106 => "RemoveObjective",
            107 => "SetDisplayObjective",
            108 => "SetScore",
            109 => "LabTable",
            110 => "UpdateBlockSynced",
            111 => "MoveEntityDelta",
            112 => "SetScoreboardIdentity",
            113 => "SetLocalPlayerAsInitialized",
            114 => "UpdateSoftEnum",
            115 => "NetworkStackLatency",
            116 => "BlockPalette (deprecated)",
            117 => "ScriptCustomEvent",
            118 => "PhotoInfoRequest",
            119 => "AvailableEntityIdentifiers",
            120 => "SubChunk",
            121 => "NetworkChunkPublisherUpdate",
            122 => "BiomeDefinitionList",
            123 => "LevelSoundEvent",
            124 => "LecternUpdate",
            125 => "VideoStreamConnect",
            126 => "AddEntity (v388)",
            127 => "RemoveEntity (v388)",
            128 => "ClientCacheStatus",
            129 => "ClientCacheStatus (v388)",
            130 => "OnScreenTextureAnimation",
            131 => "MapCreateLockedCopy",
            132 => "StructureTemplateDataRequest",
            133 => "StructureTemplateDataRequest",
            134 => "StructureTemplateDataResponse",
            135 => "UpdateBlockProperties",
            136 => "ClientboundCloseForm",
            137 => "ServerToClientHandshake (deprecated)",
            138 => "NpcDialogue",
            139 => "EduUriResource",
            140 => "CreatePhoto (deprecated)",
            141 => "AnvilDamage",
            142 => "CodeBuilder",
            143 => "CodeBuilderSource",
            144 => "PlayerAuthInput",
            145 => "CreativeContent",
            146 => "PlayerEnchantOptions",
            147 => "ItemStackRequest",
            148 => "ItemStackResponse",
            149 => "PlayerArmorDamage",
            150 => "CodeBuilderContent",
            151 => "UpdatePlayerGameType",
            152 => "EmoteList",
            153 => "PositionTrackingDBServerBroadcast",
            154 => "PositionTrackingDBClientRequest",
            155 => "DebugInfo",
            156 => "PacketViolationWarning",
            157 => "MotionPredictionHints",
            158 => "AnimateEntity",
            159 => "CameraShake",
            160 => "PlayerFog",
            161 => "CorrectPlayerMovePrediction",
            162 => "ItemComponent",
            163 => "FilterText",
            164 => "ClientboundDebugRenderer",
            165 => "SyncEntityProperty",
            166 => "AddVolumeEntity",
            167 => "RemoveVolumeEntity",
            168 => "SimulationType",
            169 => "NpcDialogue (deprecated)",
            170 => "EduUriResource (deprecated)",
            171 => "CreatePhoto (deprecated2)",
            172 => "UpdateSubChunkBlocks (deprecated2)",
            173 => "SubChunkRequest",
            174 => "DimensionData",
            175 => "AgentAction",
            176 => "ChangeMobProperty",
            177 => "LessonProgress",
            178 => "RequestAbility",
            179 => "RequestPermissions",
            180 => "ToastRequest",
            181 => "UpdateAbilities (deprecated)",
            182 => "UpdateAdventureSettings (deprecated)",
            183 => "DeathInfo",
            184 => "EditorNetwork",
            185 => "FeatureRegistry",
            186 => "ServerStats",
            187 => "UpdateAbilities",
            188 => "UpdateAdventureSettings",
            189 => "RequestNetworkSettings (deprecated)",
            190 => "GameTestRequest",
            191 => "GameTestResults",
            192 => "UpdateClientInputLocks",
            193 => "RequestNetworkSettings",
            194 => "NetworkSettings",
            195 => "PlayerStartItemCooldown",
            196 => "ScriptMessage",
            197 => "CodeBuilderSource (deprecated)",
            198 => "CameraPresets",
            199 => "UnlockedRecipes",
            200 => "CameraInstruction",
            201 => "CompressedBiomeDefinitionList",
            202 => "Deprecated (old TrimData)",
            203 => "OpenSign",
            204 => "AgentAnimation",
            205 => "RefreshEntitlements",
            206 => "ToggleCrafterSlotRequest",
            207 => "SetPlayerInventoryOptions",
            208 => "SetHud",
            209 => "AwardAchievement",
            210 => "TrimData (old)", // Old wrong ID, should be 302
            302 => "TrimData",
            321 => "CameraAimAssistInstruction",
            _ => "Unknown",
        }
    }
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
    /// Prevents duplicate or out-of-stage resource-pack response processing.
    finished_resource_pack_sending: bool,
    /// Mutable session pack event, retained after listener dispatch for negotiation and chunks.
    resource_pack_load_event: Option<SessionLoadResourcePacksEventImpl>,
    packs_to_send: VecDeque<String>,
    chunk_request_queue: VecDeque<ResourcePackChunkRequestPacket>,
    currently_sending_chunks: bool,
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
            finished_resource_pack_sending: false,
            resource_pack_load_event: None,
            packs_to_send: VecDeque::new(),
            chunk_request_queue: VecDeque::new(),
            currently_sending_chunks: false,
            protocol_version: DEFAULT_BEDROCK_PROTOCOL,
        }
    }

    /// Handle a raw packet by ID and data
    ///
    /// This deserializes packets by their ID and dispatches to the appropriate handler.
    pub async fn handle_packet_raw(&mut self, packet_id: u32, mut data: Bytes) -> PacketResult {
        // Log all incoming Bedrock packets for debugging
        let packet_name = packet_ids::packet_name(packet_id);
        info!(
            "[BEDROCK <- CLIENT] Packet ID={} (0x{:02X}) Name={} State={:?} DataLen={}",
            packet_id,
            packet_id,
            packet_name,
            self.state,
            data.len()
        );

        // Capture packet if recording enabled
        #[cfg(feature = "packet-capture")]
        {
            if let Some(recorder) = self.session.packet_recorder() {
                recorder.record_bedrock_ingress(
                    packet_id,
                    packet_name,
                    &format!("{:?}", self.state),
                    &data,
                );
            }
        }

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
            packet_ids::LOGIN => match LoginPacket::deserialize(&mut data, self.protocol_version) {
                Ok(pkt) => self.handle_login(pkt).await,
                Err(e) => {
                    warn!("Failed to deserialize Login: {:?}", e);
                    PacketResult::Disconnect
                }
            },
            packet_ids::RESOURCE_PACK_CLIENT_RESPONSE => {
                match ResourcePackClientResponsePacket::deserialize(
                    &mut data,
                    self.protocol_version,
                ) {
                    Ok(pkt) => self.handle_resource_pack_response(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize ResourcePackClientResponse: {:?}", e);
                        PacketResult::Disconnect
                    }
                }
            }
            packet_ids::RESOURCE_PACK_CHUNK_REQUEST => {
                match ResourcePackChunkRequestPacket::deserialize(&mut data, self.protocol_version)
                {
                    Ok(pkt) => self.handle_resource_pack_chunk_request(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize ResourcePackChunkRequest: {:?}", e);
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
                match SetLocalPlayerAsInitializedPacket::deserialize(
                    &mut data,
                    self.protocol_version,
                ) {
                    Ok(pkt) => self.handle_player_initialized(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize SetLocalPlayerAsInitialized: {:?}", e);
                        PacketResult::Handled
                    }
                }
            }
            packet_ids::REQUEST_CHUNK_RADIUS => {
                // Client requests chunk radius - needs to be handled during login
                match RequestChunkRadiusPacket::deserialize(&mut data, self.protocol_version) {
                    Ok(pkt) => self.handle_request_chunk_radius(pkt).await,
                    Err(e) => {
                        warn!("Failed to deserialize RequestChunkRadius: {:?}", e);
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
    async fn handle_request_network_settings(
        &mut self,
        packet: RequestNetworkSettingsPacket,
    ) -> PacketResult {
        let protocol_version = packet.protocol_version;

        // Check if protocol version is supported
        if !is_supported(protocol_version) {
            let supported = all_supported_versions();
            debug!("A client has protocol {protocol_version}, but only {supported} are supported");
            self.session.close(&unsupported_version(protocol_version, &supported, VersionCheckUtils::latest_bedrock_release())).await;
            return PacketResult::Disconnect;
        }

        // Store the protocol version in handler AND upstream session
        self.protocol_version = protocol_version;
        {
            let mut upstream = self.session.upstream().write();
            upstream.set_protocol_version(protocol_version);
        }

        debug!(
            "Client requesting network settings for protocol {}",
            protocol_version
        );

        // Send NetworkSettings response
        // Must send immediately and wait before enabling compression
        let compression_threshold = 512usize;
        let compression_level = GeyserImpl::instance().config().advanced.bedrock.compression_level as u32;
        let response = NetworkSettingsPacket {
            compression_threshold: compression_threshold as u16,
            compression_algorithm: PacketCompressionAlgorithm::ZLib,
            client_throttle_enabled: false,
            client_throttle_threshold: 0,
            client_throttle_scalar: 0.0,
        };

        // Send the packet directly through upstream and wait for it
        // Get the connection Arc while holding the lock briefly, then drop the lock
        // NOTE: No outer lock needed - Connection handles concurrency internally
        let conn = {
            let upstream = self.session.upstream().read();
            upstream.connection()
        };

        // Now send with just the Arc (no parking_lot guard held across await)
        if conn.is_closed() {
            warn!("Connection closed before sending NetworkSettings");
            return PacketResult::Disconnect;
        }
        if let Err(e) = conn.send(&response).await {
            warn!("Failed to send NetworkSettings: {:?}", e);
            return PacketResult::Disconnect;
        }

        // Now enable compression on the connection
        // This must happen AFTER NetworkSettings is sent
        self.session
            .enable_upstream_compression(compression_threshold, compression_level)
            .await;

        self.network_settings_requested = true;
        self.state = LoginState::WaitingForLogin;

        info!(
            "Network settings negotiated for protocol v{}",
            protocol_version
        );
        PacketResult::Handled
    }

    /// Handle Login packet
    ///
    /// Based on UpstreamPacketHandler.handle(LoginPacket)
    async fn handle_login(&mut self, packet: LoginPacket) -> PacketResult {
        use crate::auth::{
            create_encryption_handshake, parse_auth_payload, parse_client_data, validate_self_signed_token,
            validate_full_token, verify_client_data_jwt, verify_jwt_chain,
        };
        use bedrock_protocol_rs::packet::{AuthPayload, AuthType};

        // Check that network settings were requested first
        if !self.network_settings_requested {
            warn!("Received login without network settings request");
            self.session
                .close("Protocol error: login before network settings")
                .await;
            return PacketResult::Disconnect;
        }

        // Check for duplicate login
        if self.received_login {
            warn!("Received duplicate login packet");
            self.session.close("Protocol error: duplicate login").await;
            return PacketResult::Disconnect;
        }
        self.received_login = true;

        debug!(
            "Login packet received, protocol: {}",
            packet.protocol_version
        );

        // Regardless of auth type, we don't support guest type accounts used for splitscreen.
        //
        // Ported from: commit e75f5ab65 ("Explicitly block GUEST auth payloads") -
        // `LoginEncryptionUtils.encryptConnectionWithCert`. Upstream previously caught this
        // implicitly via a null check on the parsed xuid/displayName fields (commit 48bb5b127),
        // which was removed once CloudburstMC/Protocol started rejecting those payloads
        // earlier - that upstream-library-level guarantee doesn't apply to this port's
        // independent JWT parser, so the xuid/displayName check below is kept as well.
        if packet.auth_payload.auth_type() == AuthType::Guest {
            self.session
                .close(&crate::text::GeyserLocale::get_locale_string_log(
                    "geyser.network.remote.invalid_xbox_account",
                ))
                .await;
            return PacketResult::Disconnect;
        }

        // Keep Cloudburst's concrete payload type through validation and identity parsing.
        // FULL TokenPayload is verified against the discovered Microsoft issuer/JWKS;
        // SELF_SIGNED follows OFFLINE_CONSUMER structural/expiry checks.
        let token_signed = match &packet.auth_payload {
            AuthPayload::CertificateChain { .. } => None,
            AuthPayload::Token { token, auth_type: AuthType::SelfSigned } => {
                if let Err(error) = validate_self_signed_token(token) {
                    warn!("Rejected expired or malformed SELF_SIGNED TokenPayload: {error}");
                    self.session.close(&crate::text::GeyserLocale::get_locale_string_log("geyser.network.remote.invalid_xbox_account")).await;
                    return PacketResult::Disconnect;
                }
                Some(false)
            }
            AuthPayload::Token { token, auth_type: AuthType::Full } => {
                if let Err(error) = validate_full_token(token).await {
                    warn!("Rejected FULL Bedrock TokenPayload: {error}");
                    self.session.close(&crate::text::GeyserLocale::get_locale_string_log("geyser.network.remote.invalid_xbox_account")).await;
                    return PacketResult::Disconnect;
                }
                Some(true)
            }
            AuthPayload::Token { .. } => {
                warn!("Rejected unsupported Bedrock TokenPayload auth type");
                self.session.close(&crate::text::GeyserLocale::get_locale_string_log("geyser.network.remote.invalid_xbox_account")).await;
                return PacketResult::Disconnect;
            }
        };

        // Parse the JWT identity chain
        let mut auth_chain = match parse_auth_payload(&packet.auth_payload, packet.client_data_jwt.clone()) {
            Ok(chain) => chain,
            Err(e) => {
                warn!("Failed to parse login chain: {}", e);
                self.session
                    .close("Authentication error: invalid login data")
                    .await;
                return PacketResult::Disconnect;
            }
        };

        // Cloudburst validates the certificate payload independently of the configuration flag:
        // a one-hop certificate is an unsigned offline/proxied login; a three-hop certificate
        // must be a complete Mojang chain. It never uses remote auth type as a validation gate.
        let chain_signed = match token_signed {
            Some(signed) => signed,
            None => match verify_jwt_chain(&auth_chain.chain) {
                Ok(signed) => signed,
                Err(error) => {
                    warn!("Rejected invalid Bedrock certificate chain: {error}");
                    self.session
                        .close(&crate::text::GeyserLocale::get_locale_string_log(
                            "geyser.network.remote.invalid_xbox_account",
                        ))
                        .await;
                    return PacketResult::Disconnect;
                }
            },
        };
        auth_chain.xbox_authed = chain_signed;

        // The client-data JWS is always signed with the final identity key. Decoding it without
        // this verification would let an attacker choose another device/skin/identity payload.
        let identity_key = match auth_chain.identity.identity_public_key.as_deref() {
            Some(key) => key,
            None => {
                warn!("Rejected Bedrock login without an identity public key");
                self.session
                    .close(&crate::text::GeyserLocale::get_locale_string_log(
                        "geyser.network.remote.invalid_xbox_account",
                    ))
                    .await;
                return PacketResult::Disconnect;
            }
        };
        if let Err(error) = verify_client_data_jwt(&auth_chain.client_data_jwt, identity_key) {
            warn!("Rejected invalid Bedrock client-data JWT: {error}");
            self.session
                .close(&crate::text::GeyserLocale::get_locale_string_log(
                    "geyser.network.remote.invalid_xbox_account",
                ))
                .await;
            return PacketResult::Disconnect;
        }

        // The login has to come from whoever opened the transport, or a client could join as a
        // player whose login it got hold of. Always holds for RakNet, which knows no identities.
        // A proxy signs the login with its own key, so there is nothing to compare then.
        let waterdog = GeyserImpl::instance().config().advanced.bedrock.use_waterdogpe_forwarding;
        let identity = if waterdog { Ok(()) } else { self.session.verify_transport_identity(identity_key) };
        if let Err(reason) = identity {
            info!(
                "Refused a login from {}, {reason}",
                Geyser::instance().privacy_policy().address(self.session.address())
            );
            self.session
                .close(&crate::text::GeyserLocale::get_locale_string_log(
                    "geyser.network.remote.invalid_xbox_account",
                ))
                .await;
            return PacketResult::Disconnect;
        }

        // Parse client data (device info, skin) only after its signature has been checked.
        let client_data = match parse_client_data(&auth_chain.client_data_jwt) {
            Ok(data) => data,
            Err(e) => {
                warn!("Failed to parse client data: {}", e);
                self.session
                    .close("Authentication error: invalid client data")
                    .await;
                return PacketResult::Disconnect;
            }
        };

        // "Should always be present, but hey, why not make it safe :D" - Rust's non-optional
        // `String` fields on `IdentityData` mean this can never be a null-pointer crash the way
        // it was in Java, but a malformed/malicious chain could still leave these empty, which
        // would otherwise let a nameless player through.
        //
        // Ported from: commit 48bb5b127 ("Fix: ... fix empty xid / xname field handling"),
        // `LoginEncryptionUtils.encryptConnectionWithCert`'s `extraIdentityData`/`xuid`/
        // `displayName` null check.
        if auth_chain.identity.xuid.is_empty() || auth_chain.identity.display_name.is_empty() {
            debug!("Missing identity data in login identity claims");
            self.session
                .close(&crate::text::GeyserLocale::get_locale_string_log(
                    "geyser.network.remote.invalid_xbox_account",
                ))
                .await;
            return PacketResult::Disconnect;
        }

        info!(xbox_authenticated = auth_chain.xbox_authed, "Bedrock player login accepted");

        // This flag alone controls whether unsigned (offline/proxied) certificate payloads are
        // permitted, exactly as Java LoginEncryptionUtils#encryptConnectionWithCert does.
        let validate_bedrock_login = Geyser::try_instance()
            .map(|g| {
                let config = g.config();
                let validate_cfg = config.advanced.bedrock.validate_bedrock_login;
                debug!("Login validation: validate_bedrock_login={validate_cfg}");
                validate_cfg
            })
            .unwrap_or(false);

        let auth_type = packet.auth_payload.auth_type();
        if !chain_signed && !permits_unsigned_chain(auth_type, validate_bedrock_login) {
            warn!("Rejected unsigned Bedrock certificate");
            self.session
                .close(&crate::text::GeyserLocale::get_locale_string_log(
                    "geyser.network.remote.invalid_xbox_account",
                ))
                .await;
            return PacketResult::Disconnect;
        } else if !chain_signed {
            // Only explicit SELF_SIGNED payloads may use this configuration-controlled mode.
            debug!("Accepted configured self-signed Bedrock certificate");
        }

        if waterdog {
            let Some(identity) = &client_data.waterdog else {
                self.session.close("Did not receive IP and xuid forwarded from the proxy!").await;
                return PacketResult::Disconnect;
            };
            auth_chain.identity.xuid = identity.xuid.clone();
            self.session.set_address(std::net::SocketAddr::new(identity.ip, 0));
        }

        // Store auth and client data in session
        self.session.set_auth_chain_data(auth_chain.clone());
        self.session.set_client_data(client_data.clone());

        // Without it the login is finished right away: NetherNet encrypts everything itself and has
        // just been bound to the key of this login.
        if self.session.uses_bedrock_encryption() {
            // This packet is the final plaintext batch. Only after it has been written can the
            // stateful AES-CTR transport be enabled; all subsequent client/server batches encrypt.
            let handshake = match create_encryption_handshake(identity_key) {
                Ok(handshake) => handshake,
                Err(error) => {
                    warn!("Unable to create Bedrock encryption handshake: {error}");
                    self.session
                        .close("Authentication error: encryption handshake")
                        .await;
                    return PacketResult::Disconnect;
                }
            };
            if let Err(error) = self.session.send_handshake_and_enable_encryption(
                &ServerToClientHandshakePacket::new(handshake.jwt), handshake.encryption_key).await {
                warn!("Failed to send Bedrock encryption handshake: {error}");
                return PacketResult::Disconnect;
            }
        }

        // Fire SessionInitializeEvent here as we now know the client data
        Geyser::instance().event_bus().fire(&mut SessionInitializeEvent::new(Box::new(self.session.clone())));

        // Send PlayStatus LOGIN_SUCCESS (await to ensure delivery before next packet)
        let play_status = PlayStatusPacket {
            status: PlayStatus::LoginSuccess,
        };
        if let Err(e) = self.session.send_packet_async(&play_status).await {
            warn!("Failed to send PlayStatus: {:?}", e);
            return PacketResult::Disconnect;
        }

        // Fire and retain the mutable per-session event before negotiating packs. Listener
        // mutations must be used for every later advertisement and chunk request.
        let mut resource_pack_load_event = SessionLoadResourcePacksEventImpl::new(self.session.clone());
        Geyser::instance().event_bus().fire(&mut resource_pack_load_event);
        let integrated_pack_active = GeyserImpl::instance()
            .config()
            .gameplay
            .enable_integrated_pack
            && resource_pack_load_event.integrated_pack_registered();
        // Matches Java's `this.integratedPackActive = ...` assignment at the same point in
        // login - persisted on the session so later code (e.g. cooldown_utils::send_cooldown)
        // can read it via `GeyserSession::integrated_pack_active()`.
        self.session.set_integrated_pack_active(integrated_pack_active);

        // Use send_packet_async to ensure ordered delivery during login.
        let resource_packs_info = ResourcePacksInfoPacket {
            forced_to_accept: GeyserImpl::instance()
                .config()
                .gameplay
                .force_resource_packs
                || integrated_pack_active,
            has_addon_packs: false,
            scripting_enabled: false,
            forcing_server_packs_enabled: false,
            behavior_pack_infos: Vec::new(),
            resource_pack_infos: resource_pack_load_event.info_packet_entries(),
            world_template_id: uuid::Uuid::from_u128(0),
            world_template_version: String::new(),
            vibrant_visuals_force_disabled: !self.session.allow_vibrant_visuals(),
        };
        if let Err(e) = self.session.send_packet_async(&resource_packs_info).await {
            warn!("Failed to send ResourcePacksInfo: {:?}", e);
            return PacketResult::Disconnect;
        }

        self.resource_pack_load_event = Some(resource_pack_load_event);

        self.state = LoginState::WaitingForResourcePackResponse;

        info!("Login accepted, waiting for resource pack response");
        PacketResult::Handled
    }

    /// Handle ResourcePackClientResponse packet
    ///
    /// Ported from: UpstreamPacketHandler.handle(ResourcePackClientResponsePacket)
    /// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/UpstreamPacketHandler.java
    async fn handle_resource_pack_response(
        &mut self,
        packet: ResourcePackClientResponsePacket,
    ) -> PacketResult {
        debug!("Resource pack response: {:?}", packet.response);

        if self.finished_resource_pack_sending {
            self.session
                .close("Illegal duplicate resource pack response packet received!")
                .await;
            return PacketResult::Disconnect;
        }

        match packet.response {
            ResourcePackResponse::Completed => {
                // Client has finished applying the resource pack stack
                // Now connect to Java server
                self.finished_resource_pack_sending = true;
                self.state = LoginState::ResourcePacksComplete;

                info!("Resource packs complete, connecting to Java server...");

                // Connect to Java server (downstream)
                // Ported from: GeyserSession.connectDownstream() / authenticate()
                let login = self.fire_login_event();
                if login.is_cancelled() {
                    self.session.close(login.disconnect_reason().unwrap_or("disconnect.disconnected")).await;
                    return PacketResult::Disconnect;
                }
                self.session.set_cookies(login.cookies().clone());
                if let Err(_) = self.connect_downstream(&login).await {
                    warn!("Failed to connect to configured Java server");
                    self.session.close("Failed to connect to Java server").await;
                    return PacketResult::Disconnect;
                }

                // Note: session.connect() is called later when Java login succeeds
                // (in the Java packet handler when receiving LoginPacket/GameJoinPacket)
            }
            ResourcePackResponse::HaveAllPacks => {
                // Client has all packs (or no packs needed), send stack packet
                debug!("Client has all packs, sending ResourcePackStack");

                let stack_packet = ResourcePackStackPacket {
                    forced_to_accept: GeyserImpl::instance()
                        .config()
                        .gameplay
                        .force_resource_packs
                        || self.integrated_pack_active(),
                    behavior_packs: Vec::new(),
                    resource_packs: self
                        .resource_pack_load_event
                        .as_ref()
                        .map_or_else(Vec::new, SessionLoadResourcePacksEventImpl::ordered_packs),
                    game_version: "*".to_string(),
                    experiments: Vec::new(),
                    experiments_previously_toggled: false,
                    has_editor_packs: false,
                };
                if let Err(e) = self.session.send_packet_async(&stack_packet).await {
                    warn!("Failed to send ResourcePackStack: {:?}", e);
                    return PacketResult::Disconnect;
                }
            }
            ResourcePackResponse::SendPacks => {
                debug!("Client requesting packs: {:?}", packet.pack_ids);
                for pack_id in packet.pack_ids {
                    if self.parse_requested_pack_id(&pack_id).is_none() {
                        self.session.close("disconnectionScreen.resourcePack").await;
                        return PacketResult::Disconnect;
                    }
                    self.packs_to_send.push_back(pack_id);
                }
                if let Some(pack_id) = self.packs_to_send.pop_front() {
                    if !self.send_resource_pack_data_info(&pack_id).await {
                        return PacketResult::Disconnect;
                    }
                }
            }
            ResourcePackResponse::Refused => {
                warn!("Client refused resource packs");
                self.session.close("disconnectionScreen.resourcePack").await;
                return PacketResult::Disconnect;
            }
            ResourcePackResponse::None => {
                self.session.close("Unknown resource pack response").await;
                return PacketResult::Disconnect;
            }
        }

        PacketResult::Handled
    }

    fn parse_requested_pack_id(&self, requested: &str) -> Option<(uuid::Uuid, String)> {
        let (uuid, version) = requested.split_once('_')?;
        let uuid = uuid::Uuid::parse_str(uuid).ok()?;
        let holder = self.resource_pack_load_event.as_ref()?.packs().get(&uuid)?;
        (holder.version().to_string() == version).then(|| (uuid, version.to_string()))
    }

    fn integrated_pack_active(&self) -> bool {
        GeyserImpl::instance().config().gameplay.enable_integrated_pack
            && self.resource_pack_load_event.as_ref().is_some_and(SessionLoadResourcePacksEventImpl::integrated_pack_registered)
    }

    async fn send_resource_pack_data_info(&self, requested: &str) -> bool {
        let Some((uuid, version)) = self.parse_requested_pack_id(requested) else {
            self.session.close("disconnectionScreen.resourcePack").await;
            return false;
        };
        let holder = &self.resource_pack_load_event.as_ref().expect("resource-pack event exists after login").packs()[&uuid];
        let size = holder.codec().size();
        let packet = ResourcePackDataInfoPacket {
            pack_id: uuid.to_string(),
            pack_version: Some(version),
            max_chunk_size: CHUNK_SIZE as u32,
            chunk_count: size.div_ceil(CHUNK_SIZE as u64) as u32,
            compressed_pack_size: size as i64,
            hash: holder.codec().sha256(),
            premium: false,
            pack_type: ResourcePackType::Resources,
        };
        if let Err(error) = self.session.send_packet_async(&packet).await {
            warn!(?error, "Failed to send ResourcePackDataInfo");
            self.session.close("disconnectionScreen.resourcePack").await;
            return false;
        }
        true
    }

    async fn handle_resource_pack_chunk_request(
        &mut self,
        packet: ResourcePackChunkRequestPacket,
    ) -> PacketResult {
        if self.session.is_closed() {
            return PacketResult::Disconnect;
        }
        self.chunk_request_queue.push_back(packet);
        if self.currently_sending_chunks {
            return PacketResult::Handled;
        }
        self.currently_sending_chunks = true;
        loop {
            let Some(request) = self.chunk_request_queue.pop_front() else {
                self.currently_sending_chunks = false;
                return PacketResult::Handled;
            };
            if !self.send_resource_pack_chunk(request).await {
                self.chunk_request_queue.clear();
                self.currently_sending_chunks = false;
                return PacketResult::Disconnect;
            }
            // ee8e13727: pace every client by four ticks (200 ms), not console clients only.
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    async fn send_resource_pack_chunk(&mut self, request: ResourcePackChunkRequestPacket) -> bool {
        let Some(version) = request.pack_version.as_deref() else {
            self.session.close("disconnectionScreen.resourcePack").await;
            return false;
        };
        let Some(holder) = self
            .resource_pack_load_event
            .as_ref()
            .and_then(|event| event.packs().get(&request.pack_id))
            .cloned()
        else {
            self.session.close("disconnectionScreen.resourcePack").await;
            return false;
        };
        if holder.version().to_string() != version
            || request.chunk_index < 0
            || self.finished_resource_pack_sending
        {
            self.session.close("disconnectionScreen.resourcePack").await;
            return false;
        }
        if holder.codec().is_url_codec()
            && !self
                .resource_pack_load_event
                .as_ref()
                .map_or(true, |event| event.value(request.pack_id, ResourcePackOptionType::Fallback, true))
        {
            self.session.close("disconnectionScreen.resourcePack").await;
            return false;
        }
        let offset = match (request.chunk_index as usize).checked_mul(CHUNK_SIZE) {
            Some(offset) => offset,
            None => {
                self.session.close("disconnectionScreen.resourcePack").await;
                return false;
            }
        };
        let size = holder.codec().size() as usize;
        let length = size.saturating_sub(offset).min(CHUNK_SIZE);
        // Keep the non-Send codec stream entirely inside this synchronous scope. The session
        // task is spawned by Tokio, so no `dyn ReadSeek` may survive into the error await.
        let data = (|| -> std::io::Result<Vec<u8>> {
            let mut data = vec![0; length];
            let mut stream = holder.codec().serialize()?;
            stream.seek(SeekFrom::Start(offset as u64))?;
            stream.read_exact(&mut data)?;
            Ok(data)
        })();
        let data = match data {
            Ok(data) => data,
            Err(error) => {
                warn!(?error, "Unable to read resource pack chunk");
                self.session.close("disconnectionScreen.resourcePack").await;
                return false;
            }
        };
        if data.len() != length {
            self.session.close("disconnectionScreen.resourcePack").await;
            return false;
        }
        self.session
            .send_packet_immediately(&ResourcePackChunkDataPacket {
                pack_id: request.pack_id,
                pack_version: Some(version.to_string()),
                chunk_index: request.chunk_index,
                progress: offset as i64,
                data,
            });
        if offset.saturating_add(length) >= size {
            if let Some(next_pack) = self.packs_to_send.pop_front() {
                return self.send_resource_pack_data_info(&next_pack).await;
            }
        }
        true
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

    /// Handle PlayerAuthInput packet
    ///
    /// Based on UpstreamPacketHandler.handle(PlayerAuthInputPacket).
    ///
    /// Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/input/BedrockPlayerAuthInputTranslator.java
    ///
    /// During the login phase, movement inputs are ignored and a "Please wait"
    /// message is shown. After login but before spawn (loading screen), we send
    /// a position echo to prevent client timeout. After spawn, normal movement
    /// processing happens.
    async fn handle_player_auth_input(&mut self, packet: PlayerAuthInputPacket) -> PacketResult {
        // Ported from: BedrockPlayerAuthInputTranslator.translate() - set unconditionally,
        // before any early-return, matching Java exactly.
        self.session.set_client_ticks(packet.tick);

        // During login, show "Please wait" message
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
            return PacketResult::Handled;
        }

        // After login but before spawn - send position echo to prevent client timeout
        // The client sends PlayerAuthInput every tick during loading expecting acknowledgment.
        if !self.session.is_spawned() {
            use bedrock_protocol_rs::packet::{MoveMode, MovePlayerPacket, TeleportationCause};
            use bedrock_protocol_rs::types::Vector3f;

            let player = self.session.player_entity();
            let pos = player.position();
            let base = player.base();

            let echo = MovePlayerPacket {
                runtime_entity_id: player.geyser_id(),
                position: Vector3f::new(pos.x, pos.y, pos.z),
                rotation: Vector3f::new(base.pitch(), base.yaw(), base.yaw()),
                mode: MoveMode::Normal,
                on_ground: true,
                riding_runtime_entity_id: 0,
                teleportation_cause: TeleportationCause::Unknown,
                entity_type: 0,
                tick: packet.tick,
            };
            self.session.send_packet(&echo);

            info!(
                "Echoing position during loading - player not spawned yet (tick={})",
                packet.tick
            );
            return PacketResult::Handled;
        }

        // Keep the local sneak/block state in sync before movement or spectating handling.
        // This is the live equivalent of InputCache.processInputs(): while the sneak state is
        // unchanged it also lets a shield resume blocking as soon as its Java cooldown expires.
        let player = self.session.player_entity();
        let input = &packet.input_data;
        let sneaking = player_auth_input_sneaking(
            input,
            packet.input_mode,
            self.session.sneaking(),
            self.session.flying(),
            player
                .base()
                .get_flag(crate::entity::EntityFlag::InScaffolding),
        );

        if self.session.sneaking() != sneaking {
            if sneaking {
                self.session.start_sneaking(true);
            } else {
                self.session.stop_sneaking(true);
            }
        } else if sneaking
            && !player.base().get_flag(crate::entity::EntityFlag::Blocking)
            && !player.base().get_flag(crate::entity::EntityFlag::UsingItem)
            && self.session.attempt_to_block()
        {
            player.update_bedrock_metadata(&self.session);
        }

        // Check for pending teleport confirmation before forwarding movement.
        // Ported from: Java Geyser's BedrockMovePlayerTranslator — blocks all movement
        // while unconfirmedTeleport != null, only calling confirmTeleport().
        let bedrock_pos = (packet.position.0, packet.position.1, packet.position.2);
        if self.session.confirm_teleport(bedrock_pos) {
            // Teleport still pending — drop this movement (don't forward to Java)
            return PacketResult::Handled;
        }

        // While spectating an entity, jump cycles the camera view (first-person /
        // third-person back / third-person front) and all other movement/actions are
        // suppressed - only the client tick-end keeps flowing, so the server keeps
        // advancing the client's tick while the spectator's own inputs are otherwise ignored.
        //
        // Ported from: Java's `InputCache.processInputs()` (the jump-cycle bit:
        // `if (EntitySpectateHelper.isSpectating(session) &&
        // bedrockInput.contains(PlayerAuthInputData.JUMP_PRESSED_RAW)) { cycleMode(session); }`)
        // and `BedrockPlayerAuthInputTranslator.translate()`'s spectating early-return
        // (`if (EntitySpectateHelper.isSpectating(session)) { ...sendClientTickEnd...; return; }`),
        // both added by GeyserMC/Geyser@15559c6ad ("Add support for spectating entities on
        // Bedrock"). This port's `InputCache` (session/cache/input_cache.rs) isn't wired into
        // the live PlayerAuthInput path - this is the real one (see that module's doc comment) -
        // so both pieces are ported directly into this handler instead of round-tripping
        // through the unused cache.
        if crate::entity::spectate::EntitySpectateHelper::is_spectating(&self.session) {
            if packet
                .input_data
                .contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::JumpPressedRaw)
            {
                crate::entity::spectate::EntitySpectateHelper::cycle_mode(&self.session);
            }
            if self.session.is_spawned() {
                self.session.send_client_tick_end();
            }
            return PacketResult::Handled;
        }

        // Ported from: `BedrockPlayerAuthInputTranslator.translate()`'s
        // `session.getBlockBreakHandler().handlePlayerAuthInputPacket(packet)` call - placed
        // here (after the spectating early-return, before all other input handling) to match
        // Java's exact ordering.
        self.session
            .block_break_handler()
            .handle_player_auth_input_packet(&self.session, &packet);

        if let Some(request) = packet.item_stack_request.as_ref().filter(|_| {
            packet
                .input_data
                .contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::PerformItemStackRequest)
        }) {
            self.session
                .translate_requests(&InventoryHolderRef::Player, std::slice::from_ref(request));
        }

        // Java's `BedrockPlayerAuthInputTranslator.processVehicleInput`: the
        // packet's predicted-vehicle coordinates are only authoritative for
        // Bedrock's client-predicted boats/horses. All other `ClientVehicle`
        // kinds are stepped by our mounted `VehicleController` during the
        // session tick, using the same input values and collision simulation.
        let predicted = packet
            .input_data
            .contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::InClientPredictedInVehicle)
            && self.session.player_entity().vehicle().is_some();
        self.session.set_in_client_predicted_vehicle(predicted);
        if let Some(kind) = self.session.mounted_vehicle_kind() {
            let vehicle_input = if kind == crate::entity::vehicle::VehicleKind::Boat
                && packet.input_mode == bedrock_protocol_rs::packet::InputMode::Touch
                && packet.input_interaction_model == bedrock_protocol_rs::packet::InputInteractionModel::Classic
            {
                let left = packet.input_data.contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::PaddleLeft);
                let right = packet.input_data.contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::PaddleRight);
                if left && right { (0.0, 1.0) } else if left { (-1.0, 0.0) } else if right { (1.0, 0.0) } else { (0.0, 0.0) }
            } else {
                packet.motion
            };
            self.session.set_vehicle_input(vehicle_input);
            self.session.update_vehicle_jump_input(
                packet.input_data.contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::Jumping),
            );
            if kind == crate::entity::vehicle::VehicleKind::Boat && predicted {
                let up = packet.input_data.contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::Up);
                self.session.set_steering_left(up || packet.input_data.contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::PaddleRight));
                self.session.set_steering_right(up || packet.input_data.contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::PaddleLeft));
            }
        }
        if predicted && packet.predicted_vehicle != 0 {
            self.session.handle_client_predicted_vehicle_move(
                packet.predicted_vehicle as u64,
                crate::entity::Vec3f::new(packet.position.0, packet.position.1, packet.position.2),
                packet.vehicle_rotation,
            );
        }

        // Player is spawned - normal movement handling
        // Ported from: Java Geyser's BedrockMovePlayer.translate()
        //
        // Position is (x, y, z), rotation is (pitch, yaw, head_yaw)
        // Bedrock sends position at eye level. Java Geyser stores entity position
        // at eye level (setPositionManual(packet.getPosition())) so we do the same.
        let entity_offset = crate::entity::player::PLAYER_OFFSET;

        let player = self.session.player_entity();

        // Check actualPositionChanged BEFORE updating position (matches Java order).
        // Java: `boolean actualPositionChanged = entity.getPosition().distanceSquared(packet.getPosition()) > 4e-8;`
        // Both entity.getPosition() and packet.getPosition() are at eye-level in Java Geyser.
        let current_pos = player.position();
        let new_pos = (packet.position.0, packet.position.1, packet.position.2);
        let dist_sq = (new_pos.0 - current_pos.x).powi(2)
            + (new_pos.1 - current_pos.y).powi(2)
            + (new_pos.2 - current_pos.z).powi(2);
        let actual_position_changed = dist_sq > 4e-8;

        // Update entity position at eye level (matching Java Geyser's setPositionManual)
        player.base().set_position(crate::entity::Vec3f {
            x: new_pos.0,
            y: new_pos.1,
            z: new_pos.2,
        });
        // rotation is (pitch, yaw, head_yaw)
        player
            .base()
            .set_rotation(packet.rotation.2, packet.rotation.0, packet.rotation.2);

        // Spawn/move/despawn the invisible collision placeholder entities that let the
        // Bedrock client's own physics collide with the world border. Called unconditionally
        // on every PlayerAuthInput packet, independent of whether the position actually
        // changed, using the raw packet-reported (eye-level) position - not the delta-corrected
        // Java-space position computed below, which is for a different purpose (precise
        // server-side sync).
        //
        // Ported from: Java Geyser's `BedrockMovePlayer.translate()` -
        // `session.getWorldBorder().spawnOrMoveBorderCollision(packet.getPosition().down(VanillaEntities.PLAYER_ENTITY_OFFSET))`
        // (upstream commit b84ab9cb4, "Proper world border collision and minor visual fixes
        // (#6385)").
        let border_feet_position = crate::entity::Vec3f {
            x: new_pos.0,
            y: new_pos.1 - entity_offset,
            z: new_pos.2,
        };
        self.session
            .world_border()
            .spawn_or_move_border_collision(&self.session, border_feet_position);
        self.session.skull_cache().write().update_visible_skulls(&self.session);

        // Forward to Java server if position actually changed. The conversion promotes the
        // Bedrock floats through their decimal representation to avoid f32→f64 precision loss.
        if actual_position_changed {
            let (feet_x, feet_y, feet_z) =
                self.session.compute_java_position(new_pos, entity_offset);

            // Track vertical collision state on the player entity
            let vertical_collision = packet
                .input_data
                .contains(&bedrock_protocol_rs::packet::PlayerAuthInputData::VerticalCollision);
            player.set_colliding_vertically(vertical_collision);

            // Ported from: Java Geyser BedrockMovePlayer.translate() (current upstream pin,
            // fix originally landed in GeyserMC/Geyser@23a462d60 "More accurate ground status
            // translation" #5481). isOnGround must read *last* tick's resolved Y velocity, not
            // this tick's raw delta: VERTICAL_COLLISION and the delta in the same packet both
            // describe motion that hasn't been fully resolved into `entity.setMotion()` yet, so
            // checking the still-being-computed delta produces a one-tick-early/late ground
            // flip. `last_tick_end_velocity` below is intentionally read BEFORE it gets
            // overwritten with `packet.delta` further down this function (matching Java's
            // `entity.setLastTickEndVelocity(packet.getDelta())` running after this isOnGround
            // calculation, not before).
            //
            // Java's current condition is `hasVehicle || session.isNoClip()` -> false (the
            // isNoClip void-floor case from GeyserMC/Geyser#3521 is a separate, untracked gap
            // in this port and not part of this fix). We only have hasVehicle here.
            let on_ground = player_auth_input_on_ground(
                player.is_in_vehicle(),
                player.is_colliding_vertically(),
                player.last_tick_end_velocity().y as f64,
            );
            tracing::info!(
                "[MOVEMENT] Forwarding to Java: pos=({:.6}, {:.6}, {:.6}) on_ground={}",
                feet_x,
                feet_y,
                feet_z,
                on_ground
            );
            self.session.send_position_rotation(
                feet_x,
                feet_y,
                feet_z,
                packet.rotation.2, // yaw
                packet.rotation.0, // pitch
                on_ground,
            );
        }

        // `BedrockPlayerAuthInputTranslator` in the pinned Java Geyser sends a
        // client-tick boundary for every spawned PlayerAuthInput, not only for
        // inputs which happen to move the player.  A stationary Bedrock client
        // still advances its tick, and Paper uses those boundaries while it
        // schedules subsequent game packets such as chat commands.
        //
        // Keep this after the optional movement packet so a changed position
        // and its tick marker remain in the same order as upstream.
        if player_auth_input_needs_tick_end(self.session.is_spawned()) {
            self.session.send_client_tick_end();
        }

        // Update velocity tracking after position processing
        // Ported from: BedrockMovePlayer - moved after position update in f518aa57f
        let delta_velocity = crate::entity::base::Vec3f {
            x: packet.delta.0,
            y: packet.delta.1,
            z: packet.delta.2,
        };
        player.set_last_tick_end_velocity(delta_velocity);
        player.base().set_motion(delta_velocity);

        PacketResult::Handled
    }

    /// Handle SetLocalPlayerAsInitialized packet
    ///
    /// This is sent when the client is ready to receive world data.
    ///
    /// Ported from: BedrockSetLocalPlayerAsInitializedTranslator.java (via
    /// `BedrockSetLocalPlayerAsInitializedTranslator::translate`) - handles auth-window
    /// display for online-mode servers, the Bedrock 1.18+ boss bar/pending-inventory/form
    /// workarounds, and sending `ServerboundPlayerLoadedPacket` to complete the Java login
    /// handshake. `session.set_spawned(true)` is additionally kept here: it drives this
    /// Rust port's periodic tick-sender (see `GeyserSession::start_tick_sender`), which has
    /// no Java equivalent (Netty's event loop schedules Java Geyser's periodic ticks
    /// differently) and is unrelated to the `isInitialized`/login-handshake logic above.
    async fn handle_player_initialized(
        &mut self,
        packet: SetLocalPlayerAsInitializedPacket,
    ) -> PacketResult {
        use crate::translator::protocol::bedrock::{
            BedrockSetLocalPlayerAsInitializedTranslator,
            ServerboundSetLocalPlayerAsInitializedPacket,
        };

        let serverbound = ServerboundSetLocalPlayerAsInitializedPacket {
            runtime_entity_id: packet.runtime_entity_id,
        };
        BedrockSetLocalPlayerAsInitializedTranslator.translate(&self.session, serverbound);

        if !self.session.is_spawned() {
            info!("Player initialized and ready");
            self.session.set_spawned(true);
        }
        PacketResult::Handled
    }

    /// Handle RequestChunkRadius packet
    ///
    /// Ported from: BedrockRequestChunkRadiusTranslator.java
    ///
    /// Stores the client's desired render distance. The ChunkRadiusUpdatedPacket
    /// is sent later when the server render distance is known (from Java server
    /// login or via setServerRenderDistance).
    async fn handle_request_chunk_radius(&self, packet: RequestChunkRadiusPacket) -> PacketResult {
        let requested_radius = packet.radius;
        debug!("Client requested chunk radius: {}", requested_radius);

        // Store the client's render distance
        self.session.set_client_render_distance(requested_radius);

        // If already logged in to Java server, send Java client settings
        // (this includes render distance in the Java protocol)
        if self.session.is_logged_in() {
            self.session.send_java_client_settings();
        }

        // If server render distance is not yet set, use a default value
        // This happens during initial login before Java server connection
        if self.session.server_render_distance() == -1 {
            // Use the client's requested value, capped at 96 (max for mobile clients)
            let default_distance = requested_radius.min(96);
            self.session.set_server_render_distance(default_distance);
        }

        PacketResult::Handled
    }

    /// Route a raw packet to the appropriate translator
    ///
    /// Based on translateAndDefault() in Java
    ///
    /// # Dispatch coverage
    ///
    /// As of the audit that added the `ITEM_STACK_REQUEST`/`INTERACT`/etc. arms below, every
    /// `Bedrock*Translator` in `crate::translator::protocol::bedrock` whose wire-format packet
    /// exists in `bedrock_protocol_rs::packet` is wired into this match (or, for
    /// `SET_LOCAL_PLAYER_AS_INITIALIZED`, into `handle_packet_raw`'s login-state-machine match,
    /// which intercepts that ID before it would reach here). `EMOTE_LIST` (152) is intentionally
    /// a no-op arm, not a gap - see its own comment (Bedrock emotes are server-authoritative as
    /// of Geyser@864c62cdd, so the client's emote-piece list is never consumed).
    ///
    /// `BlockPickRequestPacket`, `BookEditPacket`, `CommandBlockUpdatePacket`,
    /// `EntityPickRequestPacket`, `StructureBlockUpdatePacket`, and
    /// `StructureTemplateDataRequestPacket` were once a real gap (missing from
    /// `bedrock_protocol_rs::packet` entirely) but are not anymore - all six now have real wire
    /// codecs (`crates/bedrock-protocol-rs/src/packet/{block_pick_request,book_edit,
    /// command_block_update,entity_pick_request,structure_block_update,
    /// structure_template_data_request}.rs`) and are dispatched below
    /// (`packet_ids::BLOCK_PICK_REQUEST` etc.), converted to their translators' local
    /// `Serverbound*Packet` shapes by the `convert_*_packet` functions further down in this
    /// file. This paragraph previously claimed otherwise; that was stale, not current.
    async fn translate_packet_raw(&self, packet_id: u32, mut data: Bytes) -> PacketResult {
        match packet_id {
            packet_ids::TEXT => {
                if let Ok(pkt) = TextPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockTextTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::COMMAND_REQUEST => {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::BedrockCommandRequestIngress,
                );
                if let Ok(pkt) = CommandRequestPacket::deserialize(&mut data, self.protocol_version)
                {
                    crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                        crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::BedrockCommandRequestDecoded,
                    );
                    BedrockCommandRequestTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::REQUEST_CHUNK_RADIUS => {
                if let Ok(pkt) =
                    RequestChunkRadiusPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockRequestChunkRadiusTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::PACKET_VIOLATION_WARNING => {
                if let Ok(pkt) =
                    PacketViolationWarningPacket::deserialize(&mut data, self.protocol_version)
                {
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
                // Ignored serializer (Geyser@864c62cdd, CodecProcessor.java):
                // Bedrock emotes are now server-authoritative (EmoteFlag::ServerSide),
                // so the client's list of available emote pieces is no longer consumed.
            }
            packet_ids::ANIMATE => {
                if let Ok(pkt) = AnimatePacket::deserialize(&mut data, self.protocol_version) {
                    BedrockAnimateTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::POSITION_TRACKING_DB_CLIENT_REQUEST => {
                if let Ok(pkt) = PositionTrackingDBClientRequestPacket::deserialize(
                    &mut data,
                    self.protocol_version,
                ) {
                    BedrockPositionTrackingDbClientRequestTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::MOVE_PLAYER => {
                // Legacy MovePlayer packet (ID 19) - sent by PrismarineJS bedrock-protocol.
                // Real Bedrock clients use PlayerAuthInput (ID 144) instead.
                // Handle identically: update local entity position and forward to Java server.
                // Subtract entity offset: Bedrock sends eye-level, Java expects feet-level.
                if let Ok(pkt) = bedrock_protocol_rs::packet::MovePlayerPacket::deserialize(
                    &mut data,
                    self.protocol_version,
                ) {
                    // Check for pending teleport confirmation before forwarding movement.
                    // Ported from: Java Geyser's BedrockMovePlayerTranslator
                    let bedrock_pos = (pkt.position.x, pkt.position.y, pkt.position.z);
                    if self.session.confirm_teleport(bedrock_pos) {
                        // Teleport still pending — drop this movement
                        return PacketResult::Handled;
                    }

                    let entity_offset = crate::entity::player::PLAYER_OFFSET;
                    let player = self.session.player_entity();

                    // Check actualPositionChanged BEFORE updating position (matches Java order)
                    let current_pos = player.position();
                    let new_pos = (pkt.position.x, pkt.position.y, pkt.position.z);
                    let dist_sq = (new_pos.0 - current_pos.x).powi(2)
                        + (new_pos.1 - current_pos.y).powi(2)
                        + (new_pos.2 - current_pos.z).powi(2);
                    let actual_position_changed = dist_sq > 4e-8;

                    // Store at eye level (matching Java Geyser's setPositionManual)
                    player.base().set_position(crate::entity::Vec3f {
                        x: new_pos.0,
                        y: new_pos.1,
                        z: new_pos.2,
                    });
                    player
                        .base()
                        .set_rotation(pkt.rotation.y, pkt.rotation.x, pkt.rotation.y);

                    self.session.skull_cache().write().update_visible_skulls(&self.session);

                    // Forward to Java if position changed. Java expects feet-level; promote the
                    // Bedrock floats through their decimal representation for exact parity.
                    if actual_position_changed {
                        let (feet_x, feet_y, feet_z) =
                            self.session.compute_java_position(new_pos, entity_offset);

                        tracing::info!(
                            "[MOVEMENT-MP19] Forwarding to Java: pos=({:.6}, {:.6}, {:.6}) on_ground={}",
                            feet_x, feet_y, feet_z, pkt.on_ground
                        );
                        self.session.send_position_rotation(
                            feet_x,
                            feet_y,
                            feet_z,
                            pkt.rotation.y, // yaw
                            pkt.rotation.x, // pitch
                            pkt.on_ground,
                        );
                        // Send ClientTickEnd immediately after movement to pair them in the
                        // same server tick. Java Geyser does this in BedrockPlayerAuthInputTranslator
                        // where both movement + ClientTickEnd are sent in the same handler call.
                        // The periodic tick sender also sends ClientTickEnd for idle ticks.
                        self.session.send_client_tick_end();
                    }
                }
            }
            packet_ids::PLAYER_ACTION => {
                if let Ok(pkt) = PlayerActionPacket::deserialize(&mut data, self.protocol_version) {
                    use crate::translator::protocol::bedrock::player_action::ServerboundPlayerActionPacket;
                    debug!(
                        "PlayerAction deserialized: action={:?} pos=({},{},{}) face={}",
                        pkt.action,
                        pkt.block_position.x,
                        pkt.block_position.y,
                        pkt.block_position.z,
                        pkt.face
                    );
                    let serverbound = ServerboundPlayerActionPacket {
                        runtime_entity_id: pkt.runtime_entity_id,
                        action: pkt.action,
                        block_position: pkt.block_position,
                        result_position: pkt.result_position,
                        facing: pkt.face,
                    };
                    BedrockPlayerActionTranslator.translate(&self.session, serverbound);
                }
            }
            packet_ids::INVENTORY_TRANSACTION => {
                let packet_len = data.len();
                match InventoryTransactionPacket::deserialize(&mut data, self.protocol_version) {
                    Ok(pkt) => {
                        use crate::translator::protocol::bedrock::inventory_transaction::*;
                        use bedrock_protocol_rs::packet::InventoryTransactionType as BrTransType;

                        let transaction_type = match pkt.transaction_type {
                            BrTransType::Normal => TransactionType::Normal,
                            BrTransType::InventoryMismatch => TransactionType::Mismatch,
                            BrTransType::ItemUse => TransactionType::ItemUse,
                            BrTransType::ItemUseOnEntity => TransactionType::ItemUseOnEntity,
                            BrTransType::ItemRelease => TransactionType::ItemRelease,
                        };

                        let actions = pkt
                            .actions
                            .iter()
                            .map(|a| TransactionAction {
                                source_type: a.source.source_type,
                                window_id: a.source.container_id,
                                source_flag: a.source.flag,
                                slot: a.slot,
                                old_item: Some(TransactionItem {
                                    network_id: a.from_item.runtime_id,
                                    count: a.from_item.count as u32,
                                    aux: a.from_item.damage as u32,
                                    block_runtime_id: a.from_item.block_runtime_id as u32,
                                }),
                                new_item: Some(TransactionItem {
                                    network_id: a.to_item.runtime_id,
                                    count: a.to_item.count as u32,
                                    aux: a.to_item.damage as u32,
                                    block_runtime_id: a.to_item.block_runtime_id as u32,
                                }),
                            })
                            .collect();

                        let item_use_data = if pkt.transaction_type == BrTransType::ItemUse {
                            let action = match pkt.action_type {
                                0 => ItemUseAction::ClickBlock,
                                1 => ItemUseAction::ClickAir,
                                2 => ItemUseAction::BreakBlock,
                                _ => ItemUseAction::ClickBlock,
                            };
                            Some(ItemUseData {
                                action,
                                block_position: (
                                    pkt.block_position.x,
                                    pkt.block_position.y as i32,
                                    pkt.block_position.z,
                                ),
                                block_face: pkt.block_face,
                                hotbar_slot: pkt.hotbar_slot,
                                held_item: None,
                                player_position: (
                                    pkt.player_position.x,
                                    pkt.player_position.y,
                                    pkt.player_position.z,
                                ),
                                click_position: (
                                    pkt.click_position.x,
                                    pkt.click_position.y,
                                    pkt.click_position.z,
                                ),
                                block_runtime_id: pkt.block_runtime_id,
                                client_prediction: pkt.client_interact_prediction.id() as i32,
                            })
                        } else {
                            None
                        };

                        let item_use_on_entity_data =
                            if pkt.transaction_type == BrTransType::ItemUseOnEntity {
                                let action = match pkt.action_type {
                                    0 => ItemUseOnEntityAction::Interact,
                                    1 => ItemUseOnEntityAction::Attack,
                                    _ => ItemUseOnEntityAction::Interact,
                                };
                                Some(ItemUseOnEntityData {
                                    entity_runtime_id: pkt.runtime_entity_id,
                                    action,
                                    hotbar_slot: pkt.hotbar_slot,
                                    held_item: None,
                                    player_position: (
                                        pkt.player_position.x,
                                        pkt.player_position.y,
                                        pkt.player_position.z,
                                    ),
                                    click_position: (
                                        pkt.click_position.x,
                                        pkt.click_position.y,
                                        pkt.click_position.z,
                                    ),
                                })
                            } else {
                                None
                            };

                        let item_release_data = if pkt.transaction_type == BrTransType::ItemRelease
                        {
                            let action = match pkt.action_type {
                                0 => ItemReleaseAction::Release,
                                1 => ItemReleaseAction::Consume,
                                _ => ItemReleaseAction::Release,
                            };
                            Some(ItemReleaseData {
                                action,
                                hotbar_slot: pkt.hotbar_slot,
                                held_item: None,
                                head_position: (
                                    pkt.head_position.x,
                                    pkt.head_position.y,
                                    pkt.head_position.z,
                                ),
                            })
                        } else {
                            None
                        };

                        let serverbound = ServerboundInventoryTransactionPacket {
                            legacy_request_id: pkt.legacy_request_id,
                            transaction_type,
                            has_network_ids: pkt.using_net_ids,
                            hotbar_slot: pkt.hotbar_slot,
                            actions,
                            item_use_data,
                            item_use_on_entity_data,
                            item_release_data,
                            legacy_slots: pkt.legacy_slots,
                        };
                        BedrockInventoryTransactionTranslator.translate(&self.session, serverbound);
                    }
                    Err(_) => {
                        log_inventory_transaction_decode_failure(self.protocol_version, packet_len);
                    }
                }
            }
            packet_ids::MOB_EQUIPMENT => {
                if let Ok(pkt) = MobEquipmentPacket::deserialize(&mut data, self.protocol_version) {
                    use crate::translator::protocol::bedrock::mob_equipment::*;
                    let container_id = match pkt.container_id {
                        0 => ContainerId::Inventory,
                        119 => ContainerId::Offhand,
                        120 => ContainerId::Armor,
                        _ => ContainerId::Inventory,
                    };
                    let item = if pkt.item.runtime_id == 0 {
                        None
                    } else {
                        Some(ItemData {
                            network_id: pkt.item.runtime_id,
                            count: pkt.item.count as u32,
                            aux: pkt.item.damage as u32,
                            block_runtime_id: pkt.item.block_runtime_id as u32,
                        })
                    };
                    let serverbound = ServerboundMobEquipmentPacket {
                        runtime_entity_id: pkt.runtime_entity_id,
                        item,
                        inventory_slot: pkt.inventory_slot,
                        hotbar_slot: pkt.hotbar_slot,
                        container_id,
                    };
                    BedrockMobEquipmentTranslator.translate(&self.session, serverbound);
                }
            }
            packet_ids::ITEM_STACK_REQUEST => {
                if let Ok(pkt) =
                    ItemStackRequestPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockItemStackRequestTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::MODAL_FORM_RESPONSE => {
                if let Ok(pkt) =
                    ModalFormResponsePacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockModalFormResponseTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::SET_PLAYER_GAME_TYPE => {
                if let Ok(pkt) =
                    SetPlayerGameTypePacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockSetPlayerGameTypeTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::INTERACT => {
                if let Ok(pkt) = InteractPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockInteractTranslator
                        .translate(&self.session, convert_interact_packet(pkt));
                }
            }
            packet_ids::CONTAINER_CLOSE => {
                if let Ok(pkt) = ContainerClosePacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockContainerCloseTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::BLOCK_ENTITY_DATA => {
                if let Ok(pkt) =
                    BlockEntityDataPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockBlockEntityDataTranslator
                        .translate(&self.session, convert_block_entity_data_packet(pkt));
                }
            }
            packet_ids::ENTITY_EVENT => {
                if let Ok(pkt) = EntityEventPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockEntityEventTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::FILTER_TEXT => {
                if let Ok(pkt) = FilterTextPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockFilterTextTranslator
                        .translate(&self.session, convert_filter_text_packet(pkt));
                }
            }
            packet_ids::SERVER_SETTINGS_REQUEST => {
                if let Ok(pkt) =
                    ServerSettingsRequestPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockServerSettingsRequestTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::SET_DEFAULT_GAME_TYPE => {
                if let Ok(pkt) =
                    SetDefaultGameTypePacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockSetDefaultGameTypeTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::SET_DIFFICULTY => {
                if let Ok(pkt) = SetDifficultyPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockSetDifficultyTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::SET_PLAYER_INVENTORY_OPTIONS => {
                if let Ok(pkt) =
                    SetPlayerInventoryOptionsPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockSetPlayerInventoryOptionsTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::TOGGLE_CRAFTER_SLOT_REQUEST => {
                if let Ok(pkt) =
                    ToggleCrafterSlotRequestPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockToggleCrafterSlotRequestTranslator.translate(
                        &self.session,
                        convert_toggle_crafter_slot_request_packet(pkt),
                    );
                }
            }
            packet_ids::EMOTE => {
                if let Ok(pkt) = EmotePacket::deserialize(&mut data, self.protocol_version) {
                    BedrockEmoteTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::LECTERN_UPDATE => {
                if let Ok(pkt) = LecternUpdatePacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockLecternUpdateTranslator
                        .translate(&self.session, convert_lectern_update_packet(pkt));
                }
            }
            packet_ids::LEVEL_SOUND_EVENT => {
                if let Ok(pkt) =
                    LevelSoundEventPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockLevelSoundEventTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::NETWORK_STACK_LATENCY => {
                if let Ok(pkt) =
                    NetworkStackLatencyPacket::deserialize(&mut data, self.protocol_version)
                {
                    BedrockNetworkStackLatencyTranslator.translate(&self.session, pkt);
                }
            }
            packet_ids::BLOCK_PICK_REQUEST => if let Ok(packet) = BlockPickRequestPacket::deserialize(&mut data, self.protocol_version) { BedrockBlockPickRequestTranslator.translate(&self.session, convert_block_pick_request_packet(packet)); },
            packet_ids::ENTITY_PICK_REQUEST => if let Ok(packet) = EntityPickRequestPacket::deserialize(&mut data, self.protocol_version) { BedrockEntityPickRequestTranslator.translate(&self.session, convert_entity_pick_request_packet(packet)); },
            packet_ids::BOOK_EDIT => if let Ok(packet) = BookEditPacket::deserialize(&mut data, self.protocol_version) { if let Some(packet) = convert_book_edit_packet(packet) { BedrockBookEditTranslator.translate(&self.session, packet); } },
            packet_ids::COMMAND_BLOCK_UPDATE => if let Ok(packet) = CommandBlockUpdatePacket::deserialize(&mut data, self.protocol_version) { BedrockCommandBlockUpdateTranslator.translate(&self.session, convert_command_block_update_packet(packet)); },
            packet_ids::STRUCTURE_BLOCK_UPDATE => if let Ok(packet) = StructureBlockUpdatePacket::deserialize(&mut data, self.protocol_version) { BedrockStructureBlockUpdateTranslator.translate(&self.session, convert_structure_block_update_packet(packet)); },
            packet_ids::STRUCTURE_TEMPLATE_DATA_REQUEST => if let Ok(packet) = StructureTemplateDataRequestPacket::deserialize(&mut data, self.protocol_version) { if let Some(packet) = convert_structure_template_data_request_packet(packet) { BedrockStructureTemplateDataRequestTranslator.translate(&self.session, packet); } },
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

    /// Lets extensions choose the Java server, or refuse the player.
    fn fire_login_event(&self) -> SessionLoginEvent {
        let geyser = Geyser::instance();
        let connection = Box::new(self.session.clone());
        let mut event = SessionLoginEvent::new(connection, geyser.config().remote.clone(), HashMap::new());
        geyser.event_bus().fire(&mut event);
        event
    }

    /// Connect to the downstream Java server
    ///
    /// Ported from: GeyserSession.connectDownstream()
    ///
    /// Creates a connection to the Java server and starts the packet handling loop.
    /// The session.connect() method is called later when Java login succeeds.
    async fn connect_downstream(&mut self, login: &SessionLoginEvent) -> Result<(), anyhow::Error> {
        use crate::network::DownstreamSession;
        use bytes::BytesMut;
        use geyserite_protocol_java::packet::RawPacket;
        use geyserite_protocol_java::packets::handshake::{ClientIntentionPacket, HandshakeIntent};
        use geyserite_protocol_java::packets::login::ServerboundLoginHelloPacket;
        use geyserite_protocol_java::ProtocolState;

        let geyser = Geyser::instance();
        let config = geyser.config();
        let remote = login.remote_server();
        let remote_addr = resolve_java_server(&remote.address, remote.port).await?;
        let proxy_preamble = if config.advanced.java.use_haproxy_protocol {
            if !remote_addr.ip().is_loopback() {
                return Err(anyhow::anyhow!("HAProxy protocol requires a loopback Gate backend"));
            }
            Some(crate::network::downstream::proxy_protocol_v1(
                self.session.address(),
                remote_addr,
            ))
        } else {
            None
        };

        // The configured backend address may identify private infrastructure. Connection
        // diagnostics deliberately retain the outcome but never publish topology or player
        // identity in normal logs.
        info!("Connecting to configured Java server");

        // Connect to Java server
        #[cfg(feature = "packet-capture")]
        let downstream_result =
            DownstreamSession::connect(remote_addr, Arc::downgrade(&self.session), proxy_preamble)
                .await;

        #[cfg(not(feature = "packet-capture"))]
        let downstream_result = DownstreamSession::connect(remote_addr, proxy_preamble).await;

        let downstream = match downstream_result {
            Ok(downstream) => {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::TcpConnected,
                );
                downstream
            }
            Err(_) => {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::TcpConnectFailed,
                );
                return Err(anyhow::anyhow!("Java backend connection failed"));
            }
        };

        // Store the downstream session
        self.session.set_downstream(downstream);

        // === Send handshake packet ===
        // Ported from: MCProtocolLib ClientSession.connect()
        let protocol_version = geyserite_protocol_java::client::PROTOCOL_VERSION;
        let client_data = self.session.client_data()
            .ok_or_else(|| anyhow::anyhow!("Floodgate client data is unavailable"))?;
        let auth_chain = self.session.auth_chain_data();
        let mut hostname = if remote.forward_hostname && !client_data.server_address.is_empty() {
            client_data.server_address.clone()
        } else {
            remote.address.clone()
        };
        if remote.auth_type == geyserite_api::AuthType::Floodgate {
            let cipher = Geyser::instance().floodgate_cipher()
                .ok_or_else(|| anyhow::anyhow!("Floodgate cipher is unavailable"))?;
            let auth = auth_chain.as_ref().ok_or_else(|| anyhow::anyhow!("Floodgate identity is unavailable"))?;
            let subscriber = Geyser::instance().skin_uploader().and_then(|uploader| uploader.subscriber());
            let suffix = |subscriber| cipher.hostname_suffix(
                &hostname,
                &client_data.game_version,
                &auth.identity.display_name,
                &auth.identity.xuid,
                client_data.device_os as i32,
                &client_data.language_code,
                client_data.ui_profile as i32,
                client_data.current_input_mode as i32,
                self.session.address().ip(),
                subscriber,
            );
            // Without the subscriber we send the skins to the server ourselves, so a name that would
            // get too long can do without it
            hostname = suffix(subscriber.as_ref().map(|(id, code)| (*id, code.as_str())))
                .or_else(|_| suffix(None))
                .map_err(|_| anyhow::anyhow!("Floodgate hostname encryption failed"))?;
        }
        let validate_hostname = if remote.auth_type == geyserite_api::AuthType::Floodgate {
            crate::util::floodgate::validate_floodgate_java_handshake_hostname(&hostname)
        } else {
            crate::util::floodgate::validate_java_handshake_hostname(&hostname)
        };
        validate_hostname
            .map_err(|_| anyhow::anyhow!("Java handshake hostname is invalid"))?;
        let port = remote.port as u16;

        let intent = if login.transferring() { HandshakeIntent::Transfer } else { HandshakeIntent::Login };
        let handshake = ClientIntentionPacket::new(protocol_version, hostname, port, intent);
        let mut buf = BytesMut::new();
        handshake.encode(&mut buf);

        debug!(
            "[JAVA -> SERVER] Packet ID=0 (0x00) Name=Handshake State=Handshake DataLen={} (intent=Login, proto={})",
            buf.len(), protocol_version
        );

        let handshake_raw = RawPacket::new(0, buf.freeze()); // Handshake is always ID 0

        // Send handshake packet using downstream session (captures packet if enabled)
        // Clone DownstreamSession from within read guard, then drop guard before awaiting
        let downstream_clone = {
            let downstream_guard = self.session.downstream().read();
            downstream_guard.as_ref().cloned()
        };

        if let Some(ds) = downstream_clone {
            if let Err(e) = ds.send_packet(&handshake_raw) {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::DownstreamSendFailed,
                );
                return Err(anyhow::anyhow!("Failed to send handshake: {:?}", e));
            }
            crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::HandshakeQueued,
            );
            // Transition to Login state
            ds.set_state(ProtocolState::Login).await;
        }

        debug!("Sent handshake packet, transitioning to Login state");

        // === Send login hello packet ===
        // Get player info from session
        let (username, uuid) = {
            let auth_chain = self.session.auth_chain_data();
            match auth_chain.as_ref() {
                Some(auth) => (
                    crate::util::floodgate::java_login_username(&auth.identity.display_name),
                    auth.identity.uuid,
                ),
                None => {
                    return Err(anyhow::anyhow!("No auth data available for login"));
                }
            }
        };

        let login_hello = ServerboundLoginHelloPacket::new(username.clone(), uuid);
        let mut buf = BytesMut::new();
        login_hello.encode(&mut buf);

        debug!(
            "[JAVA -> SERVER] Packet ID=0 (0x00) Name=LoginHello State=Login DataLen={}",
            buf.len()
        );

        let login_raw = RawPacket::new(0, buf.freeze()); // Login Hello is ID 0 in Login state

        // Send login hello packet using downstream session (captures packet if enabled)
        // Clone DownstreamSession from within read guard, then drop guard before awaiting
        let downstream_clone = {
            let downstream_guard = self.session.downstream().read();
            downstream_guard.as_ref().cloned()
        };

        if let Some(ds) = downstream_clone {
            if let Err(e) = ds.send_packet(&login_raw) {
                crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                    crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::DownstreamSendFailed,
                );
                return Err(anyhow::anyhow!("Failed to send login hello: {:?}", e));
            }
            crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::LoginHelloQueued,
            );
        }

        info!("Sent Java login request");

        // Start Java packet handling loop
        let session = self.session.clone();
        tokio::spawn(async move {
            if let Err(e) = Self::handle_java_packets(session).await {
                warn!("Java packet handler error: {:?}", e);
            }
        });

        // Transition to playing state (Java login will complete the flow)
        self.state = LoginState::Playing;

        Ok(())
    }

    /// Handle packets from the Java server
    ///
    /// Ported from: GeyserSessionAdapter + ClientListener in Java
    ///
    /// This loop receives packets from the Java server and routes them to
    /// the appropriate handler based on protocol state:
    /// - LOGIN: JavaLoginHandler - handles login compression, success, etc.
    /// - CONFIGURATION: JavaConfigHandler - handles registry data, known packs, etc.
    /// - GAME: JavaPacketHandler - handles gameplay packets
    ///
    /// Uses standalone recv to avoid lock contention with state changes.
    async fn handle_java_packets(session: Arc<GeyserSession>) -> Result<(), anyhow::Error> {
        use crate::network::java_config_handler::JavaConfigHandler;
        use crate::network::java_handler::JavaPacketHandler;
        use crate::network::java_login_handler::JavaLoginHandler;
        use geyserite_protocol_java::{recv_raw_standalone, ProtocolState};

        // Create handlers for each protocol state
        let login_handler = JavaLoginHandler::new(session.clone());
        let config_handler = JavaConfigHandler::new(session.clone());
        let game_handler = JavaPacketHandler::new(session.clone());

        // Track if we should send StartGame to Bedrock client after config phase
        let mut config_complete = false;

        // Take recv components for lock-free recv loop
        // Clone the downstream session to avoid holding lock across await
        let downstream_clone = {
            let ds_guard = session.downstream().read();
            ds_guard.as_ref().cloned()
        };

        let (mut read_half, mut recv_codec, mut read_buffer, connected, compression_threshold) = {
            if let Some(downstream) = downstream_clone {
                match downstream.take_recv_components().await {
                    Some(components) => components,
                    None => {
                        crate::downstream_lifecycle_diagnostic::record_downstream_receive_failure_terminal();
                        eprintln!("[JAVA HANDLER] Failed to take recv components");
                        return Err(anyhow::anyhow!("Failed to take recv components"));
                    }
                }
            } else {
                crate::downstream_lifecycle_diagnostic::record_downstream_receive_failure_terminal();
                eprintln!("[JAVA HANDLER] No downstream session");
                return Err(anyhow::anyhow!("No downstream session"));
            }
        };

        // Initialize prev_state with actual current state
        let mut prev_state = {
            let ds_guard = session.downstream().read();
            ds_guard
                .as_ref()
                .map(|ds| ds.state_sync())
                .unwrap_or(ProtocolState::Handshake)
        };

        eprintln!(
            "[JAVA HANDLER] Started Java packet handler loop (lock-free recv), initial state: {:?}",
            prev_state
        );

        // Process packets until the connection closes
        let mut packet_count = 0u32;
        loop {
            // Check if connected (lock-free)
            if !connected.load(std::sync::atomic::Ordering::Acquire) {
                eprintln!(
                    "[JAVA RECV LOOP] Connection closed after {} packets",
                    packet_count
                );
                break;
            }

            // Get current state (lock-free)
            let state = {
                let ds_guard = session.downstream().read();
                ds_guard
                    .as_ref()
                    .map(|ds| ds.state_sync())
                    .unwrap_or(prev_state)
            };

            // Log state transitions
            if state != prev_state {
                info!("[JAVA] State transition: {:?} -> {:?}", prev_state, state);
                prev_state = state;
            }

            // Receive packet using standalone function (no lock needed!)
            let packet_result = recv_raw_standalone(
                &mut read_half,
                &mut recv_codec,
                &mut read_buffer,
                &connected,
                &compression_threshold,
            )
            .await;

            match packet_result {
                Ok(Some(packet)) => {
                    packet_count += 1;
                    // Log Java packet reception
                    let java_name = java_packet_ids::packet_name(state, packet.id);
                    if packet_count <= 100 || packet_count % 100 == 0 {
                        info!(
                            "[JAVA <- SERVER #{:04}] Packet ID={} (0x{:02X}) Name={} State={:?} DataLen={}",
                            packet_count, packet.id, packet.id, java_name, state, packet.data.len()
                        );
                    }

                    // Dispatch based on protocol state
                    match state {
                        ProtocolState::Login => {
                            // Handle login packets
                            let login_complete = login_handler
                                .handle_packet(packet.id, packet.data.clone())
                                .await;
                            if login_complete {
                                info!("[JAVA] Login phase complete, transitioning to CONFIGURATION state");
                            }
                        }
                        ProtocolState::Configuration => {
                            // Handle configuration packets
                            config_handler.handle_packet(packet.id, packet.data.clone());

                            // Note: We do NOT call session.connect() here!
                            // The connect() is called from JavaLoginTranslator when the
                            // Java Login (JoinGame) packet arrives in Game state.
                            if !config_complete && session.is_logged_in() {
                                config_complete = true;
                                info!("[JAVA] Configuration complete, waiting for Login packet in Game state");
                            }
                        }
                        ProtocolState::Game => {
                            // Handle game packets
                            if packet_count <= 100 || packet_count % 100 == 0 {
                                eprintln!(
                                    "[HANDLER] Dispatching to game_handler: packet_id={}",
                                    packet.id
                                );
                            }
                            game_handler.handle_packet(&packet);
                        }
                        _ => {
                            debug!("[JAVA] Received packet in unexpected state: {:?}", state);
                        }
                    }

                    // Yield to allow other tasks to run
                    tokio::task::yield_now().await;
                }
                Ok(None) => {
                    // No packet available, continue loop
                    continue;
                }
                Err(e) => {
                    crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
                        crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::DownstreamReceiveFailed,
                    );
                    eprintln!(
                        "[JAVA RECV LOOP] Error after {} packets: {:?}",
                        packet_count, e
                    );
                    break;
                }
            }
        }

        // Clean up
        crate::downstream_lifecycle_diagnostic::record_downstream_lifecycle(
            crate::downstream_lifecycle_diagnostic::DownstreamLifecycleEvent::DownstreamClosed,
        );
        session.clear_downstream();
        info!(
            "[JAVA] Java packet handler stopped after {} packets",
            packet_count
        );

        Ok(())
    }
}

/// Bedrock packet bytes and decoder text can contain client-controlled identity.
/// Never expose either merely because address logging is enabled.
pub(crate) fn log_inventory_transaction_decode_failure(protocol_version: i32, packet_len: usize) {
    warn!(
        "Failed to deserialize InventoryTransaction (version={}, {} bytes, payload=redacted)",
        protocol_version,
        packet_len
    );
}

#[cfg(test)]
mod unsupported_version_tests {
    use super::*;

    #[test]
    fn tells_who_has_to_update() {
        GeyserLocale::load_geyser_locale("en_US").unwrap();
        let (old, new) = (DEFAULT_BEDROCK_PROTOCOL - 1, DEFAULT_BEDROCK_PROTOCOL + 1);
        assert!(unsupported_version(old, "26.40", None).starts_with("Outdated Bedrock client! "));
        let server = unsupported_version(new, "26.40", Some(new + 1));
        assert!(server.starts_with("Outdated Geyser proxy! ") && server.ends_with("26.40"), "{server}");
        assert!(unsupported_version(new, "26.40", Some(new)).contains("https://geysermc.org/download"));
    }
}

#[cfg(test)]
mod authentication_policy_tests {
    use super::permits_unsigned_chain;
    use bedrock_protocol_rs::packet::AuthType;

    #[test]
    fn unsigned_full_and_unknown_are_fail_closed_when_validation_is_disabled() {
        assert!(!permits_unsigned_chain(AuthType::Full, false));
        assert!(!permits_unsigned_chain(AuthType::Unknown, false));
        assert!(!permits_unsigned_chain(AuthType::Guest, false));
    }

    #[test]
    fn only_self_signed_obeys_the_validation_switch() {
        assert!(permits_unsigned_chain(AuthType::SelfSigned, false));
        assert!(!permits_unsigned_chain(AuthType::SelfSigned, true));
    }
}

/// Java packet ID to name mapping for debugging
mod java_packet_ids {
    use geyserite_protocol_java::ProtocolState;

    /// Get human-readable packet name from ID and protocol state
    pub fn packet_name(state: ProtocolState, id: i32) -> &'static str {
        match state {
            ProtocolState::Handshake => "Handshake",
            ProtocolState::Login => login_packet_name(id),
            ProtocolState::Configuration => config_packet_name(id),
            ProtocolState::Game => game_packet_name(id),
            _ => "Unknown",
        }
    }

    fn login_packet_name(id: i32) -> &'static str {
        match id {
            0 => "LoginDisconnect",
            1 => "LoginHello (EncryptionRequest)",
            2 => "LoginFinished (LoginSuccess)",
            3 => "LoginCompression",
            4 => "CustomQuery (LoginPluginRequest)",
            5 => "CookieRequest",
            _ => "Unknown Login",
        }
    }

    fn config_packet_name(id: i32) -> &'static str {
        match id {
            0 => "CookieRequest",
            1 => "CustomPayload (PluginMessage)",
            2 => "Disconnect",
            3 => "FinishConfiguration",
            4 => "KeepAlive",
            5 => "Ping",
            6 => "ResetChat",
            7 => "RegistryData",
            8 => "RemoveResourcePack",
            9 => "ResourcePackPush",
            10 => "StoreCookie",
            11 => "Transfer",
            12 => "UpdateEnabledFeatures",
            13 => "UpdateTags",
            14 => "SelectKnownPacks",
            15 => "CustomReportDetails",
            16 => "ServerLinks",
            17 => "CodeOfConduct",
            18 => "ShowDialog",
            19 => "ClearDialog",
            _ => "Unknown Config",
        }
    }

    fn game_packet_name(id: i32) -> &'static str {
        match id {
            0 => "BundleDelimiter",
            1 => "AddEntity",
            2 => "AddExperienceOrb",
            3 => "Animate",
            4 => "AwardStats",
            5 => "BlockChangedAck",
            6 => "BlockDestruction",
            7 => "BlockEntityData",
            8 => "BlockEvent",
            9 => "BlockUpdate",
            10 => "BossEvent",
            11 => "ChangeDifficulty",
            12 => "ChunkBatchFinished",
            13 => "ChunkBatchStart",
            14 => "ChunksBiomes",
            15 => "ClearTitles",
            16 => "CommandSuggestions",
            17 => "Commands",
            18 => "ContainerClose",
            19 => "ContainerSetContent",
            20 => "ContainerSetData",
            21 => "ContainerSetSlot",
            22 => "CookieRequest",
            23 => "Cooldown",
            24 => "CustomChatCompletions",
            25 => "CustomPayload",
            26 => "DamageEvent",
            27 => "DebugSample",
            28 => "DeleteChat",
            29 => "Disconnect",
            30 => "DisguisedChat",
            31 => "EffectSound",
            32 => "EntityEvent",
            33 => "EntityPositionSync",
            34 => "Explode",
            35 => "ForgetLevelChunk",
            36 => "GameEvent",
            37 => "HorseScreenOpen",
            38 => "HurtAnimation",
            39 => "InitializeBorder",
            40 => "KeepAlive",
            41 => "LevelChunkWithLight",
            42 => "LevelEvent",
            43 => "LevelParticles",
            44 => "LightUpdate",
            45 => "Login (JoinGame)",
            46 => "MapItemData",
            47 => "MerchantOffers",
            48 => "MoveEntityPos",
            49 => "MoveEntityPosRot",
            50 => "MoveMinecart",
            51 => "MoveEntityRot",
            52 => "MoveVehicle",
            53 => "OpenBook",
            54 => "OpenScreen",
            55 => "OpenSignEditor",
            56 => "Ping",
            57 => "PongResponse",
            58 => "PlaceGhostRecipe",
            59 => "PlayerAbilities",
            60 => "PlayerChat",
            61 => "PlayerCombatEnd",
            62 => "PlayerCombatEnter",
            63 => "PlayerCombatKill",
            64 => "PlayerInfoRemove",
            65 => "PlayerInfoUpdate",
            66 => "PlayerLookAt",
            67 => "PlayerPosition",
            68 => "PlayerRotation",
            69 => "RecipeBookAdd",
            70 => "RecipeBookRemove",
            71 => "RecipeBookSettings",
            72 => "RemoveEntities",
            73 => "RemoveMobEffect",
            74 => "ResetScore",
            75 => "RemoveResourcePack",
            76 => "ResourcePackPush",
            77 => "Respawn",
            78 => "RotateHead",
            79 => "SectionBlocksUpdate",
            80 => "SelectAdvancementsTab",
            81 => "ServerData",
            82 => "SetActionBarText",
            83 => "SetBorderCenter",
            84 => "SetBorderLerpSize",
            85 => "SetBorderSize",
            86 => "SetBorderWarningDelay",
            87 => "SetBorderWarningDistance",
            88 => "SetCamera",
            89 => "SetCenterChunk",
            90 => "SetCursorItem",
            91 => "SetChunkCacheRadius",
            92 => "SetDefaultSpawnPosition",
            93 => "SetDisplayObjective",
            94 => "SetEntityData",
            95 => "SetEntityLink",
            96 => "SetEntityMotion",
            97 => "SetEquipment",
            98 => "SetExperience",
            99 => "SetHealth",
            100 => "SetObjective",
            101 => "SetPassengers",
            102 => "SetPlayerInventory",
            103 => "SetPlayerTeam",
            104 => "SetScore",
            105 => "SetSimulationDistance",
            106 => "SetSubtitleText",
            107 => "SetTime",
            108 => "SetTitleText",
            109 => "SetTitlesAnimation",
            110 => "SoundEntity",
            111 => "Sound",
            112 => "StartConfiguration",
            113 => "StopSound",
            114 => "StoreCookie",
            115 => "SystemChat",
            116 => "TabList",
            117 => "TagQuery",
            118 => "TakeItemEntity",
            119 => "TeleportEntity",
            120 => "TickingState",
            121 => "TickingStep",
            122 => "Transfer",
            123 => "UpdateAdvancements",
            124 => "UpdateAttributes",
            125 => "UpdateMobEffect",
            126 => "UpdateRecipes",
            127 => "UpdateTags",
            128 => "ProjectilePower",
            129 => "CustomReportDetails",
            130 => "ServerLinks",
            131 => "TestInstance",
            132 => "CodeOfConduct",
            133 => "ShowDialog",
            134 => "ClearDialog",
            _ => "Unknown Game",
        }
    }
}

/// Computes `isOnGround` for a PlayerAuthInput tick.
///
/// Ported from: org/geysermc/geyser/translator/protocol/bedrock/entity/player/input/BedrockMovePlayer.java
/// (current upstream pin; the last-tick-velocity fix originally landed in
/// GeyserMC/Geyser@23a462d60, "More accurate ground status translation" #5481)
///
/// `last_tick_end_velocity_y` must be the Y velocity resolved at the END of the PREVIOUS tick
/// (i.e. read before this tick's `packet.delta` overwrites it), not the current packet's delta -
/// that's the timing bug the upstream commit fixed. `colliding_vertically` should already
/// reflect the current tick's VERTICAL_COLLISION flag (Java sets that field earlier in the same
/// tick via `entity.setCollidingVertically(...)`, immediately before this calculation, so it is
/// current-tick even though the velocity term is last-tick).
///
/// The `hasVehicle` branch matches Java's `hasVehicle || session.isNoClip()` (isNoClip is a
/// separate, untracked void-floor gap in this port - see GeyserMC/Geyser#3521 - and not part of
/// this fix).
fn player_auth_input_on_ground(
    is_in_vehicle: bool,
    colliding_vertically: bool,
    last_tick_end_velocity_y: f64,
) -> bool {
    if is_in_vehicle {
        false
    } else {
        colliding_vertically && last_tick_end_velocity_y < 0.0
    }
}

/// Java Geyser closes every spawned Bedrock `PlayerAuthInput` with a Java
/// `ServerboundClientTickEndPacket`, including stationary inputs.  This must
/// remain independent of movement-delta filtering: a Bedrock client advances
/// its tick even when its position did not change.
fn player_auth_input_needs_tick_end(is_spawned: bool) -> bool {
    is_spawned
}

/// Resolves the local sneak state from one Bedrock authoritative-input packet.
///
/// Ported from `InputCache.isSneaking()`. Start and stop may coexist; Bedrock's enum-set order
/// processes `STOP_SNEAKING` after `START_SNEAKING`, so stop wins. Touch clients descending
/// scaffolding use the persistent/raw flags instead of repeatedly toggling start and stop.
fn player_auth_input_sneaking(
    input: &std::collections::HashSet<bedrock_protocol_rs::packet::PlayerAuthInputData>,
    input_mode: bedrock_protocol_rs::packet::InputMode,
    current_sneaking: bool,
    flying: bool,
    in_scaffolding: bool,
) -> bool {
    use bedrock_protocol_rs::packet::{InputMode, PlayerAuthInputData};

    if flying {
        return input.contains(&PlayerAuthInputData::Descend)
            || input.contains(&PlayerAuthInputData::SneakDown);
    }

    if input_mode == InputMode::Touch
        && in_scaffolding
        && input.contains(&PlayerAuthInputData::PersistSneak)
    {
        return input.contains(&PlayerAuthInputData::DescendBlock)
            && input.contains(&PlayerAuthInputData::SneakCurrentRaw);
    }

    if input.contains(&PlayerAuthInputData::StopSneaking) {
        false
    } else if input.contains(&PlayerAuthInputData::StartSneaking) {
        true
    } else {
        current_sneaking
    }
}

/// Converts a wire-format `InteractPacket` (bedrock-protocol-rs) into the
/// `BedrockInteractTranslator`'s translator-local `ServerboundInteractPacket`.
///
/// Extracted from `translate_packet_raw`'s `INTERACT` arm so the field mapping (the part of
/// the dispatch wiring most likely to hide a transposition/off-by-one bug) is unit-testable
/// without constructing a `GeyserSession`.
fn convert_interact_packet(pkt: InteractPacket) -> ServerboundInteractPacket {
    let action = match pkt.action {
        bedrock_protocol_rs::packet::InteractAction::None => GeyseriteInteractAction::None,
        bedrock_protocol_rs::packet::InteractAction::Interact => GeyseriteInteractAction::Interact,
        bedrock_protocol_rs::packet::InteractAction::Damage => GeyseriteInteractAction::Damage,
        bedrock_protocol_rs::packet::InteractAction::LeaveVehicle => {
            GeyseriteInteractAction::LeaveVehicle
        }
        bedrock_protocol_rs::packet::InteractAction::Mouseover => {
            GeyseriteInteractAction::Mouseover
        }
        bedrock_protocol_rs::packet::InteractAction::NpcOpen => GeyseriteInteractAction::NpcOpen,
        bedrock_protocol_rs::packet::InteractAction::OpenInventory => {
            GeyseriteInteractAction::OpenInventory
        }
    };
    let (mouse_x, mouse_y, mouse_z) = pkt
        .mouse_position
        .map(|p| (p.x, p.y, p.z))
        .unwrap_or((0.0, 0.0, 0.0));
    ServerboundInteractPacket {
        action,
        target_runtime_entity_id: pkt.runtime_entity_id,
        mouse_x,
        mouse_y,
        mouse_z,
    }
}

/// Converts a wire-format `BlockEntityDataPacket` into
/// `BedrockBlockEntityDataTranslator`'s `ServerboundBlockEntityDataPacket`.
///
/// Extracted from `translate_packet_raw`'s `BLOCK_ENTITY_DATA` arm for unit testing (see
/// `convert_interact_packet` doc comment for why).
fn convert_block_entity_data_packet(
    pkt: BlockEntityDataPacket,
) -> ServerboundBlockEntityDataPacket {
    ServerboundBlockEntityDataPacket {
        x: pkt.block_position.x,
        y: pkt.block_position.y as i32,
        z: pkt.block_position.z,
        nbt: pkt.data,
    }
}

/// Converts a wire-format `FilterTextPacket` into `BedrockFilterTextTranslator`'s
/// `ServerboundFilterTextPacket`.
///
/// Extracted from `translate_packet_raw`'s `FILTER_TEXT` arm for unit testing (see
/// `convert_interact_packet` doc comment for why).
fn convert_filter_text_packet(pkt: FilterTextPacket) -> ServerboundFilterTextPacket {
    ServerboundFilterTextPacket {
        text: pkt.text,
        from_server: pkt.from_server,
    }
}

/// Converts a wire-format `ToggleCrafterSlotRequestPacket` into
/// `BedrockToggleCrafterSlotRequestTranslator`'s `ServerboundToggleCrafterSlotRequestPacket`.
///
/// Extracted from `translate_packet_raw`'s `TOGGLE_CRAFTER_SLOT_REQUEST` arm for unit testing
/// (see `convert_interact_packet` doc comment for why).
fn convert_toggle_crafter_slot_request_packet(
    pkt: ToggleCrafterSlotRequestPacket,
) -> ServerboundToggleCrafterSlotRequestPacket {
    ServerboundToggleCrafterSlotRequestPacket {
        x: pkt.block_position.x,
        y: pkt.block_position.y,
        z: pkt.block_position.z,
        slot: pkt.slot,
        disabled: pkt.disabled,
    }
}

/// Converts a wire-format `LecternUpdatePacket` into `BedrockLecternUpdateTranslator`'s
/// `ServerboundLecternUpdatePacket`.
///
/// Extracted from `translate_packet_raw`'s `LECTERN_UPDATE` arm for unit testing (see
/// `convert_interact_packet` doc comment for why).
fn convert_lectern_update_packet(pkt: LecternUpdatePacket) -> ServerboundLecternUpdatePacket {
    ServerboundLecternUpdatePacket {
        page: pkt.page,
        total_pages: pkt.total_pages,
        block_x: pkt.block_position.x,
        block_y: pkt.block_position.y,
        block_z: pkt.block_position.z,
        drop_book: pkt.dropping_book,
    }
}

fn convert_block_pick_request_packet(pkt: BlockPickRequestPacket) -> ServerboundBlockPickRequestPacket {
    ServerboundBlockPickRequestPacket { x: pkt.block_position.x, y: pkt.block_position.y, z: pkt.block_position.z, include_data: pkt.add_user_data, hotbar_slot: pkt.hotbar_slot }
}

fn convert_entity_pick_request_packet(pkt: EntityPickRequestPacket) -> ServerboundEntityPickRequestPacket {
    ServerboundEntityPickRequestPacket { runtime_entity_id: pkt.runtime_entity_id, hotbar_slot: pkt.hotbar_slot, with_data: pkt.with_data }
}

fn convert_book_edit_packet(pkt: BookEditPacket) -> Option<ServerboundBookEditPacket> {
    let inventory_slot = u8::try_from(pkt.inventory_slot).ok()?;
    let page_index = u8::try_from(pkt.page_number).ok()?;
    let secondary_page_index = u8::try_from(pkt.secondary_page_number).ok()?;
    let action = match pkt.action {
        bedrock_protocol_rs::packet::BookEditAction::ReplacePage => ServerboundBookEditAction::ReplacePage,
        bedrock_protocol_rs::packet::BookEditAction::AddPage => ServerboundBookEditAction::AddPage,
        bedrock_protocol_rs::packet::BookEditAction::DeletePage => ServerboundBookEditAction::DeletePage,
        bedrock_protocol_rs::packet::BookEditAction::SwapPages => ServerboundBookEditAction::SwapPages,
        bedrock_protocol_rs::packet::BookEditAction::SignBook => ServerboundBookEditAction::Sign,
    };
    Some(ServerboundBookEditPacket { action, inventory_slot, page_index, secondary_page_index, text: pkt.text, photo_name: pkt.photo_name, title: pkt.title, author: pkt.author, xuid: pkt.xuid })
}

fn convert_command_block_update_packet(pkt: CommandBlockUpdatePacket) -> ServerboundCommandBlockUpdatePacket {
    let mode = match pkt.mode {
        bedrock_protocol_rs::packet::CommandBlockMode::Impulse => crate::translator::protocol::bedrock::BedrockCommandBlockMode::Impulse,
        bedrock_protocol_rs::packet::CommandBlockMode::Repeat => crate::translator::protocol::bedrock::BedrockCommandBlockMode::Repeat,
        bedrock_protocol_rs::packet::CommandBlockMode::Chain => crate::translator::protocol::bedrock::BedrockCommandBlockMode::Chain,
    };
    ServerboundCommandBlockUpdatePacket { is_block: pkt.is_block, block_x: pkt.block_position.x, block_y: pkt.block_position.y, block_z: pkt.block_position.z, minecart_entity_id: pkt.minecart_runtime_entity_id, command: pkt.command, last_output: pkt.last_output, name: pkt.name, should_track_output: pkt.output_tracked, tick_delay: pkt.tick_delay as i32, execute_on_first_tick: pkt.executing_on_first_tick, mode, conditional: pkt.conditional, redstone_mode: pkt.redstone_mode }
}

fn convert_structure_block_update_packet(pkt: StructureBlockUpdatePacket) -> ServerboundStructureBlockUpdatePacket {
    use crate::translator::protocol::bedrock::{StructureAnimationMode, StructureMirror, StructureMode, StructureRotation, StructureSettings};
    let structure_mode = match pkt.structure_type { bedrock_protocol_rs::types::StructureBlockType::Data => StructureMode::Data, bedrock_protocol_rs::types::StructureBlockType::Save => StructureMode::Save, bedrock_protocol_rs::types::StructureBlockType::Load => StructureMode::Load, bedrock_protocol_rs::types::StructureBlockType::Corner => StructureMode::Corner, bedrock_protocol_rs::types::StructureBlockType::Invalid => StructureMode::Invalid, bedrock_protocol_rs::types::StructureBlockType::Export => StructureMode::Export };
    let rotation = match pkt.settings.rotation { bedrock_protocol_rs::types::StructureRotation::None => StructureRotation::None, bedrock_protocol_rs::types::StructureRotation::Rotate90 => StructureRotation::Rotate90, bedrock_protocol_rs::types::StructureRotation::Rotate180 => StructureRotation::Rotate180, bedrock_protocol_rs::types::StructureRotation::Rotate270 => StructureRotation::Rotate270 };
    let mirror = match pkt.settings.mirror { bedrock_protocol_rs::types::StructureMirror::None => StructureMirror::None, bedrock_protocol_rs::types::StructureMirror::X => StructureMirror::X, bedrock_protocol_rs::types::StructureMirror::Z => StructureMirror::Z, bedrock_protocol_rs::types::StructureMirror::Xz => StructureMirror::Xz };
    let animation_mode = match pkt.settings.animation_mode { bedrock_protocol_rs::types::StructureAnimationMode::None => StructureAnimationMode::None, bedrock_protocol_rs::types::StructureAnimationMode::Layer => StructureAnimationMode::Layer, bedrock_protocol_rs::types::StructureAnimationMode::Blocks => StructureAnimationMode::Block };
    let settings = StructureSettings { palette_name: pkt.settings.palette_name, ignore_entities: pkt.settings.ignoring_entities, ignore_blocks: pkt.settings.ignoring_blocks, non_ticking_players_and_ticking_areas: pkt.settings.non_ticking_players_and_ticking_areas_enabled, size_x: pkt.settings.size.x, size_y: pkt.settings.size.y, size_z: pkt.settings.size.z, offset_x: pkt.settings.offset.x, offset_y: pkt.settings.offset.y, offset_z: pkt.settings.offset.z, last_editing_player_entity_id: pkt.settings.last_edited_by_entity_id as u64, rotation, mirror, animation_mode, animation_seconds: pkt.settings.animation_seconds, integrity: pkt.settings.integrity_value, integrity_seed: pkt.settings.integrity_seed as u32, pivot_x: pkt.settings.pivot.x, pivot_y: pkt.settings.pivot.y, pivot_z: pkt.settings.pivot.z };
    ServerboundStructureBlockUpdatePacket { block_x: pkt.block_position.x, block_y: pkt.block_position.y, block_z: pkt.block_position.z, structure_name: pkt.name, data_field: pkt.data_field, include_players: pkt.including_players, show_bounding_box: pkt.bounding_box_visible, structure_mode, settings, redstone_save_mode: pkt.redstone_save_mode as i32, should_trigger: pkt.powered, waterlogged: pkt.waterlogged }
}

fn convert_structure_template_data_request_packet(pkt: StructureTemplateDataRequestPacket) -> Option<ServerboundStructureTemplateDataRequestPacket> {
    use crate::translator::protocol::bedrock::StructureTemplateRequestType;
    let request_type = match pkt.operation { bedrock_protocol_rs::types::StructureTemplateRequestOperation::ExportFromSavedMode => StructureTemplateRequestType::ExportFromSaveMode, bedrock_protocol_rs::types::StructureTemplateRequestOperation::ExportFromLoadMode => StructureTemplateRequestType::ExportFromLoadMode, bedrock_protocol_rs::types::StructureTemplateRequestOperation::QuerySavedStructure => StructureTemplateRequestType::QuerySavedStructure, bedrock_protocol_rs::types::StructureTemplateRequestOperation::Import => StructureTemplateRequestType::ImportFromSaveMode, bedrock_protocol_rs::types::StructureTemplateRequestOperation::None => return None };
    Some(ServerboundStructureTemplateDataRequestPacket { structure_name: pkt.name, block_x: pkt.position.x, block_y: pkt.position.y, block_z: pkt.position.z, request_type })
}

#[cfg(test)]
mod dispatch_wiring_tests {
    //! Regression tests for the `translate_packet_raw` dispatch-table wiring added to fix the
    //! Bedrock->Java packet-handling audit: `translate_packet_raw`'s match statement previously
    //! covered only ~13 of the ~36 ported `Bedrock*Translator`s, so packets like
    //! `ItemStackRequestPacket` (id 147, the modern server-authoritative inventory protocol)
    //! were silently dropped even though a fully-implemented translator already existed.
    //!
    //! These tests cover the two things most likely to silently break in that kind of wiring
    //! fix without a compiler error:
    //!   1. A `packet_ids::X` constant drifting from the real packet's `PACKET_ID` (this bit a
    //!      prior version of this file for real - `packet_name()`'s debug table, which is
    //!      *not* used for dispatch, has wrong IDs for `LecternUpdate` (124 vs the real 104),
    //!      `SetPlayerInventoryOptions` (207 vs 227), and `ToggleCrafterSlotRequest` (206 vs
    //!      306) - so this suite asserts each new dispatch ID against the packet's own
    //!      `VersionedPacket::PACKET_ID`/`packet_id()`, not that unreliable table).
    //!   2. The wire-packet -> translator-local `Serverbound*Packet` field-mapping glue
    //!      (`convert_*` functions above) transposing or dropping a field.
    //!
    //! A full end-to-end `PacketHandler::translate_packet_raw()` test (real bytes in, real
    //! `GeyserSession`-observable effect out) would be the strongest proof, but this port has
    //! no lightweight way to construct a `GeyserSession` in a unit test yet - see this repo's
    //! root `CLAUDE.md`, "Packet Replay Testing" section: constructing a session currently
    //! requires a real upstream connection, which is exactly the "Required refactoring" (remove
    //! the `OnceCell<Geyser>` singleton, make `Geyser` instantiable, let the test harness create
    //! in-memory connections) that section documents as not yet done. Until that lands, these
    //! tests cover what's actually feasible without it: the two failure modes above.

    use super::*;
    use bedrock_protocol_rs::packet::VersionedPacket as _;
    use bedrock_protocol_rs::types::Vector3f;

    #[test]
    fn item_stack_request_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::ITEM_STACK_REQUEST,
            ItemStackRequestPacket::PACKET_ID
        );
    }

    #[test]
    fn modal_form_response_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::MODAL_FORM_RESPONSE,
            ModalFormResponsePacket::packet_id()
        );
    }

    #[test]
    fn set_player_game_type_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::SET_PLAYER_GAME_TYPE,
            SetPlayerGameTypePacket::packet_id()
        );
    }

    #[test]
    fn interact_id_matches_real_packet_id() {
        assert_eq!(packet_ids::INTERACT, InteractPacket::packet_id());
    }

    #[test]
    fn container_close_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::CONTAINER_CLOSE,
            ContainerClosePacket::packet_id()
        );
    }

    #[test]
    fn block_entity_data_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::BLOCK_ENTITY_DATA,
            BlockEntityDataPacket::PACKET_ID
        );
    }

    #[test]
    fn entity_event_id_matches_real_packet_id() {
        assert_eq!(packet_ids::ENTITY_EVENT, EntityEventPacket::packet_id());
    }

    #[test]
    fn filter_text_id_matches_real_packet_id() {
        assert_eq!(packet_ids::FILTER_TEXT, FilterTextPacket::packet_id());
    }

    #[test]
    fn server_settings_request_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::SERVER_SETTINGS_REQUEST,
            ServerSettingsRequestPacket::packet_id()
        );
    }

    #[test]
    fn set_default_game_type_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::SET_DEFAULT_GAME_TYPE,
            SetDefaultGameTypePacket::packet_id()
        );
    }

    #[test]
    fn set_difficulty_id_matches_real_packet_id() {
        assert_eq!(packet_ids::SET_DIFFICULTY, SetDifficultyPacket::packet_id());
    }

    #[test]
    fn set_player_inventory_options_id_matches_real_packet_id() {
        // Regression: the debug-only packet_name() table says 207 here; the real ID is 227.
        assert_eq!(
            packet_ids::SET_PLAYER_INVENTORY_OPTIONS,
            SetPlayerInventoryOptionsPacket::packet_id()
        );
    }

    #[test]
    fn toggle_crafter_slot_request_id_matches_real_packet_id() {
        // Regression: the debug-only packet_name() table says 206 here; the real ID is 306.
        assert_eq!(
            packet_ids::TOGGLE_CRAFTER_SLOT_REQUEST,
            ToggleCrafterSlotRequestPacket::packet_id()
        );
    }

    #[test]
    fn emote_id_matches_real_packet_id() {
        assert_eq!(packet_ids::EMOTE, EmotePacket::PACKET_ID);
    }

    #[test]
    fn lectern_update_id_matches_real_packet_id() {
        // Regression: the debug-only packet_name() table says 124 here; the real ID is 104.
        assert_eq!(packet_ids::LECTERN_UPDATE, LecternUpdatePacket::PACKET_ID);
    }

    #[test]
    fn level_sound_event_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::LEVEL_SOUND_EVENT,
            LevelSoundEventPacket::packet_id()
        );
    }

    #[test]
    fn network_stack_latency_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::NETWORK_STACK_LATENCY,
            NetworkStackLatencyPacket::PACKET_ID
        );
    }

    #[test]
    fn set_local_player_as_initialized_id_matches_real_packet_id() {
        assert_eq!(
            packet_ids::SET_LOCAL_PLAYER_AS_INITIALIZED,
            SetLocalPlayerAsInitializedPacket::packet_id()
        );
    }

    #[test]
    fn inbound_editor_packet_ids_match_wire_packets() {
        assert_eq!(packet_ids::BLOCK_PICK_REQUEST, BlockPickRequestPacket::packet_id());
        assert_eq!(packet_ids::ENTITY_PICK_REQUEST, EntityPickRequestPacket::packet_id());
        assert_eq!(packet_ids::BOOK_EDIT, BookEditPacket::packet_id());
        assert_eq!(packet_ids::COMMAND_BLOCK_UPDATE, CommandBlockUpdatePacket::packet_id());
        assert_eq!(packet_ids::STRUCTURE_BLOCK_UPDATE, StructureBlockUpdatePacket::packet_id());
        assert_eq!(packet_ids::STRUCTURE_TEMPLATE_DATA_REQUEST, StructureTemplateDataRequestPacket::packet_id());
    }

    #[test]
    fn inbound_editor_packet_converters_preserve_live_translator_fields() {
        let block = convert_block_pick_request_packet(BlockPickRequestPacket { block_position: bedrock_protocol_rs::types::Vector3i::new(1, 2, 3), add_user_data: true, hotbar_slot: 5 });
        assert_eq!((block.x, block.y, block.z, block.include_data, block.hotbar_slot), (1, 2, 3, true, 5));
        let book = convert_book_edit_packet(BookEditPacket { action: bedrock_protocol_rs::packet::BookEditAction::SignBook, inventory_slot: 1, title: "Title".into(), author: "Author".into(), ..Default::default() }).unwrap();
        assert_eq!(book.action, ServerboundBookEditAction::Sign);
        assert_eq!((book.title, book.author), ("Title".to_string(), "Author".to_string()));
        assert!(convert_book_edit_packet(BookEditPacket { inventory_slot: 256, ..Default::default() }).is_none());
    }

    #[test]
    fn convert_interact_packet_maps_action_and_entity_id() {
        let pkt = InteractPacket {
            action: bedrock_protocol_rs::packet::InteractAction::LeaveVehicle,
            runtime_entity_id: 12345,
            mouse_position: None,
        };
        let serverbound = convert_interact_packet(pkt);
        assert_eq!(serverbound.action, GeyseriteInteractAction::LeaveVehicle);
        assert_eq!(serverbound.target_runtime_entity_id, 12345);
        assert_eq!(
            (
                serverbound.mouse_x,
                serverbound.mouse_y,
                serverbound.mouse_z
            ),
            (0.0, 0.0, 0.0)
        );
    }

    #[test]
    fn convert_interact_packet_maps_mouse_position_when_present() {
        let pkt = InteractPacket {
            action: bedrock_protocol_rs::packet::InteractAction::Mouseover,
            runtime_entity_id: 42,
            mouse_position: Some(Vector3f::new(1.0, 2.0, 3.0)),
        };
        let serverbound = convert_interact_packet(pkt);
        assert_eq!(serverbound.action, GeyseriteInteractAction::Mouseover);
        assert_eq!(
            (
                serverbound.mouse_x,
                serverbound.mouse_y,
                serverbound.mouse_z
            ),
            (1.0, 2.0, 3.0)
        );
    }

    #[test]
    fn convert_interact_packet_maps_every_action_variant_distinctly() {
        // Guards against a copy-paste mapping bug collapsing two Bedrock actions onto the
        // same translator-local variant.
        use bedrock_protocol_rs::packet::InteractAction as BedrockAction;
        let cases = [
            (BedrockAction::None, GeyseriteInteractAction::None),
            (BedrockAction::Interact, GeyseriteInteractAction::Interact),
            (BedrockAction::Damage, GeyseriteInteractAction::Damage),
            (
                BedrockAction::LeaveVehicle,
                GeyseriteInteractAction::LeaveVehicle,
            ),
            (BedrockAction::Mouseover, GeyseriteInteractAction::Mouseover),
            (BedrockAction::NpcOpen, GeyseriteInteractAction::NpcOpen),
            (
                BedrockAction::OpenInventory,
                GeyseriteInteractAction::OpenInventory,
            ),
        ];
        for (bedrock_action, expected) in cases {
            let pkt = InteractPacket {
                action: bedrock_action,
                runtime_entity_id: 0,
                mouse_position: None,
            };
            assert_eq!(convert_interact_packet(pkt).action, expected);
        }
    }

    #[test]
    fn convert_block_entity_data_packet_maps_position_and_nbt_without_transposing_axes() {
        use bedrock_protocol_rs::packet::BlockPosition;

        let pkt = BlockEntityDataPacket {
            block_position: BlockPosition {
                x: 10,
                y: 20,
                z: -30,
            },
            data: vec![1, 2, 3],
        };
        let serverbound = convert_block_entity_data_packet(pkt);
        assert_eq!((serverbound.x, serverbound.y, serverbound.z), (10, 20, -30));
        assert_eq!(serverbound.nbt, vec![1, 2, 3]);
    }

    #[test]
    fn convert_filter_text_packet_preserves_text_and_from_server_flag() {
        let pkt = FilterTextPacket {
            text: "hello".to_string(),
            from_server: false,
        };
        let serverbound = convert_filter_text_packet(pkt);
        assert_eq!(serverbound.text, "hello");
        assert!(!serverbound.from_server);
    }

    #[test]
    fn convert_toggle_crafter_slot_request_packet_maps_all_fields() {
        use bedrock_protocol_rs::packet::BlockPos;

        let pkt = ToggleCrafterSlotRequestPacket {
            block_position: BlockPos { x: 5, y: 6, z: 7 },
            slot: 3,
            disabled: true,
        };
        let serverbound = convert_toggle_crafter_slot_request_packet(pkt);
        assert_eq!((serverbound.x, serverbound.y, serverbound.z), (5, 6, 7));
        assert_eq!(serverbound.slot, 3);
        assert!(serverbound.disabled);
    }

    #[test]
    fn convert_lectern_update_packet_maps_pages_and_position_without_transposing() {
        use bedrock_protocol_rs::types::Vector3i;

        let pkt = LecternUpdatePacket {
            page: 4,
            total_pages: 20,
            block_position: Vector3i { x: 1, y: 2, z: 3 },
            dropping_book: false,
        };
        let serverbound = convert_lectern_update_packet(pkt);
        assert_eq!(serverbound.page, 4);
        assert_eq!(serverbound.total_pages, 20);
        assert_eq!(
            (
                serverbound.block_x,
                serverbound.block_y,
                serverbound.block_z
            ),
            (1, 2, 3)
        );
        assert!(!serverbound.drop_book);
    }
}

#[cfg(test)]
mod player_auth_input_on_ground_tests {
    use super::player_auth_input_on_ground;

    // Ported from: BedrockMovePlayer.translate()'s isOnGround calculation
    // (GeyserMC/Geyser@23a462d60, "More accurate ground status translation" #5481).

    #[test]
    fn on_ground_when_colliding_vertically_and_falling_last_tick() {
        // The landing tick: VERTICAL_COLLISION is set this tick, and the player was still
        // moving downward at the end of the previous tick. This is the exact scenario the
        // timing-bug fix targets - previously this port only checked `vertical_collision` and
        // ignored velocity direction entirely.
        assert!(player_auth_input_on_ground(false, true, -0.5));
    }

    #[test]
    fn not_on_ground_when_colliding_vertically_but_moving_upward() {
        // e.g. the tick a jump starts: VERTICAL_COLLISION can still read true from the previous
        // resting position, but last tick's resolved Y velocity is now positive (jumping up),
        // so the player must not be reported as on ground.
        assert!(!player_auth_input_on_ground(false, true, 0.42));
    }

    #[test]
    fn not_on_ground_when_colliding_vertically_but_velocity_is_zero() {
        assert!(!player_auth_input_on_ground(false, true, 0.0));
    }

    #[test]
    fn not_on_ground_when_not_colliding_vertically() {
        // Airborne and falling - no vertical collision reported, so never on ground regardless
        // of velocity sign.
        assert!(!player_auth_input_on_ground(false, false, -1.0));
    }

    #[test]
    fn never_on_ground_while_in_vehicle_even_if_colliding_and_falling() {
        // Matches Java's `hasVehicle -> isOnGround = false` branch: VERTICAL_COLLISION is not
        // reliable while riding a vehicle, so it must never be used to derive ground state.
        assert!(!player_auth_input_on_ground(true, true, -0.5));
    }
}

#[cfg(test)]
mod player_auth_input_tick_end_tests {
    use std::sync::Arc;
    use std::time::Duration;

    use bedrock_protocol_rs::packet::PlayerAuthInputPacket;
    use bytes::BytesMut;
    use geyserite_protocol_java::codec::PacketCodec;
    use geyserite_protocol_java::packet::RawPacket;
    use geyserite_protocol_java::packets::serverbound::{
        ServerboundClientTickEndPacket, ServerboundMovePlayerPosRotPacket,
    };
    use tokio::io::AsyncReadExt;
    use tokio::net::{TcpListener, TcpStream};

    use super::PacketHandler;
    use crate::network::{DownstreamSession, DEFAULT_BEDROCK_PROTOCOL};
    use crate::session::GeyserSession;
    use crate::translator::inventory::InventoryTranslatorRegistry;

    /// Make the real handler write through the real `DownstreamSession` TCP send task and
    /// capture the decoded Java wire packets. `set_self_ref` is intentionally omitted: this
    /// keeps the session's unrelated idle-tick task out of the deterministic capture while
    /// preserving the exact handler/downstream send path under test.
    async fn handler_with_java_wire_capture(spawned: bool) -> (PacketHandler, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test Java TCP listener must bind");
        let downstream = DownstreamSession::connect(listener.local_addr().unwrap(), None)
            .await
            .expect("test downstream must connect to local TCP listener");
        let (capture, _) = listener
            .accept()
            .await
            .expect("test Java TCP listener must accept downstream");

        let session = Arc::new(GeyserSession::new(
            bedrock_protocol_rs::Connection::for_test().await,
            DEFAULT_BEDROCK_PROTOCOL,
            Arc::new(InventoryTranslatorRegistry::new()),
        ));
        session.set_spawned(spawned);
        session.set_downstream(downstream);

        (PacketHandler::new(session), capture)
    }

    async fn read_java_wire_packets(capture: &mut TcpStream, expected: usize) -> Vec<RawPacket> {
        let codec = PacketCodec::new();
        let mut buffer = BytesMut::new();
        let mut packets = Vec::with_capacity(expected);

        while packets.len() < expected {
            let read = tokio::time::timeout(Duration::from_secs(1), capture.read_buf(&mut buffer))
                .await
                .expect("timed out waiting for a Java downstream packet")
                .expect("failed to read Java downstream packet");
            assert_ne!(read, 0, "Java downstream closed before the expected packets arrived");

            while let Some(packet) = codec
                .decode(&mut buffer)
                .expect("Java downstream wire packet must decode")
            {
                packets.push(packet);
            }
        }

        packets
    }

    fn player_auth_input(position: (f32, f32, f32)) -> PlayerAuthInputPacket {
        PlayerAuthInputPacket {
            position,
            ..PlayerAuthInputPacket::new()
        }
    }

    #[tokio::test]
    async fn spawned_stationary_input_writes_exact_empty_java_tick_end_packet() {
        let (mut handler, mut capture) = handler_with_java_wire_capture(true).await;

        // SessionPlayerEntity's default position is the origin, so this is a genuine stationary
        // PlayerAuthInput: the handler must still close the Java client tick.
        handler
            .handle_player_auth_input(player_auth_input((0.0, 0.0, 0.0)))
            .await;

        let packets = read_java_wire_packets(&mut capture, 1).await;
        assert_eq!(packets.len(), 1);
        assert_eq!(packets[0].id, ServerboundClientTickEndPacket::PACKET_ID);
        assert!(packets[0].data.is_empty(), "ClientTickEnd must have an empty payload");
    }

    #[tokio::test]
    async fn spawned_movement_writes_position_rotation_then_java_tick_end() {
        let (mut handler, mut capture) = handler_with_java_wire_capture(true).await;

        handler
            .handle_player_auth_input(player_auth_input((1.0, 0.0, 0.0)))
            .await;

        let packets = read_java_wire_packets(&mut capture, 2).await;
        assert_eq!(
            packets.iter().map(|packet| packet.id).collect::<Vec<_>>(),
            vec![
                ServerboundMovePlayerPosRotPacket::PACKET_ID,
                ServerboundClientTickEndPacket::PACKET_ID,
            ],
            "the Java tick marker must close, never precede, its movement packet"
        );
        assert!(packets[1].data.is_empty(), "ClientTickEnd must have an empty payload");
    }

    #[tokio::test]
    async fn pre_spawn_input_writes_no_java_tick_or_movement_packets() {
        let (mut handler, mut capture) = handler_with_java_wire_capture(false).await;

        handler
            .handle_player_auth_input(player_auth_input((1.0, 0.0, 0.0)))
            .await;

        let unexpected = tokio::time::timeout(Duration::from_millis(100), capture.read_u8()).await;
        assert!(
            unexpected.is_err(),
            "pre-spawn PlayerAuthInput must not write Java ClientTickEnd or movement packets"
        );
    }
}

#[cfg(test)]
mod player_auth_input_sneaking_tests {
    use std::collections::HashSet;

    use bedrock_protocol_rs::packet::{InputMode, PlayerAuthInputData};

    use super::player_auth_input_sneaking;

    fn inputs(flags: &[PlayerAuthInputData]) -> HashSet<PlayerAuthInputData> {
        flags.iter().copied().collect()
    }

    #[test]
    fn start_and_stop_in_same_tick_resolves_to_stop() {
        let input = inputs(&[
            PlayerAuthInputData::StartSneaking,
            PlayerAuthInputData::StopSneaking,
        ]);
        assert!(!player_auth_input_sneaking(
            &input,
            InputMode::Mouse,
            true,
            false,
            false,
        ));
    }

    #[test]
    fn flying_uses_descend_inputs_instead_of_toggle_inputs() {
        let input = inputs(&[
            PlayerAuthInputData::StartSneaking,
            PlayerAuthInputData::Descend,
        ]);
        assert!(player_auth_input_sneaking(
            &input,
            InputMode::Gamepad,
            false,
            true,
            false,
        ));

        let input = inputs(&[PlayerAuthInputData::StartSneaking]);
        assert!(!player_auth_input_sneaking(
            &input,
            InputMode::Gamepad,
            true,
            true,
            false,
        ));
    }

    #[test]
    fn touch_scaffolding_uses_persistent_raw_descend_state() {
        let input = inputs(&[
            PlayerAuthInputData::PersistSneak,
            PlayerAuthInputData::DescendBlock,
            PlayerAuthInputData::SneakCurrentRaw,
        ]);
        assert!(player_auth_input_sneaking(
            &input,
            InputMode::Touch,
            false,
            false,
            true,
        ));

        let input = inputs(&[
            PlayerAuthInputData::PersistSneak,
            PlayerAuthInputData::DescendBlock,
        ]);
        assert!(!player_auth_input_sneaking(
            &input,
            InputMode::Touch,
            true,
            false,
            true,
        ));
    }

    #[test]
    fn no_change_flags_preserve_current_state() {
        assert!(player_auth_input_sneaking(
            &HashSet::new(),
            InputMode::Mouse,
            true,
            false,
            false,
        ));
    }
}
