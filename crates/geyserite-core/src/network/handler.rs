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
    AnimatePacket,
    BlockEntityDataPacket,
    BlockPickRequestPacket,
    BookEditPacket,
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
    NetworkStackLatencyPacket,
    PacketViolationWarningPacket,
    PlayerActionPacket,
    PlayerAuthInputPacket,
    PositionTrackingDBClientRequestPacket,
    RequestChunkRadiusPacket,
    // Login packets
    RequestNetworkSettingsPacket,
    ResourcePackChunkRequestPacket,
    ResourcePackClientResponsePacket,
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

use super::protocol::DEFAULT_BEDROCK_PROTOCOL;
use super::resource_packs::PackTransfer;
use crate::inventory::InventoryHolderRef;
use crate::session::GeyserSession;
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

use crate::translator::PacketTranslator;
use crate::text::GeyserLocale;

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
    /// The client has all resource packs. Its packets are translated from now on.
    Playing,
}

/// Handles packets from a Bedrock client during login and gameplay
///
/// Based on Java's UpstreamPacketHandler class.
/// Manages the login state machine and dispatches packets to translators.
pub struct PacketHandler {
    /// The session this handler is for
    pub(super) session: Arc<GeyserSession>,
    /// Current login state
    pub(super) state: LoginState,
    /// Whether network settings have been requested
    pub(super) network_settings_requested: bool,
    /// Whether login packet was received
    pub(super) received_login: bool,
    /// The resource packs for the player, once they logged in
    pub(super) packs: Option<Arc<PackTransfer>>,
    /// Protocol version being used
    pub(super) protocol_version: i32,
}

impl PacketHandler {
    /// Create a new packet handler for a session
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self {
            session,
            state: LoginState::WaitingForNetworkSettings,
            network_settings_requested: false,
            received_login: false,
            packs: None,
            protocol_version: DEFAULT_BEDROCK_PROTOCOL,
        }
    }

    /// Handle a raw packet by ID and data
    ///
    /// This deserializes packets by their ID and dispatches to the appropriate handler.
    pub async fn handle_packet_raw(&mut self, packet_id: u32, mut data: Bytes) -> PacketResult {
        // Log all incoming Bedrock packets for debugging
        let packet_name = packet_ids::packet_name(packet_id);
        debug!(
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
                    Ok(pkt) => self.handle_resource_pack_response(pkt),
                    Err(e) => {
                        warn!("Failed to deserialize ResourcePackClientResponse: {:?}", e);
                        PacketResult::Disconnect
                    }
                }
            }
            packet_ids::RESOURCE_PACK_CHUNK_REQUEST => {
                match ResourcePackChunkRequestPacket::deserialize(&mut data, self.protocol_version)
                {
                    Ok(pkt) => self.handle_resource_pack_chunk_request(pkt),
                    Err(e) => {
                        warn!("Failed to deserialize ResourcePackChunkRequest: {:?}", e);
                        PacketResult::Disconnect
                    }
                }
            }
            // The client understood the key for the encryption. There is nothing to answer.
            packet_ids::CLIENT_TO_SERVER_HANDSHAKE => PacketResult::Handled,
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

        // Doesn't notice a player who only looks around
        if self.session.is_logging_in() && packet.motion != (0.0, 0.0) {
            let title = GeyserLocale::get_player_locale_string("geyser.auth.login.wait", &self.session.locale(), &[]);
            self.session.send_packet(&SetTitlePacket { title_type: TitleType::Actionbar, text: title, ..Default::default() });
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
    /// handshake.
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
            packet_ids::REQUEST_CHUNK_RADIUS => {
                if let Ok(pkt) = RequestChunkRadiusPacket::deserialize(&mut data, self.protocol_version) {
                    BedrockRequestChunkRadiusTranslator.translate(&self.session, pkt);
                }
            }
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
    use crate::network::downstream::DownstreamReader;
    use crate::network::{DownstreamSession, DEFAULT_BEDROCK_PROTOCOL};
    use crate::session::GeyserSession;
    use crate::translator::inventory::InventoryTranslatorRegistry;

    /// Make the real handler write through the real `DownstreamSession` TCP send task and
    /// capture the decoded Java wire packets. `set_self_ref` is intentionally omitted: this
    /// keeps the session's unrelated idle-tick task out of the deterministic capture while
    /// preserving the exact handler/downstream send path under test.
    async fn handler_with_java_wire_capture(spawned: bool) -> (PacketHandler, TcpStream, DownstreamReader) {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("test Java TCP listener must bind");
        let (downstream, reader) = DownstreamSession::connect(listener.local_addr().unwrap(), None)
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

        (PacketHandler::new(session), capture, reader)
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
        let (mut handler, mut capture, _reader) = handler_with_java_wire_capture(true).await;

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
        let (mut handler, mut capture, _reader) = handler_with_java_wire_capture(true).await;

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
        let (mut handler, mut capture, _reader) = handler_with_java_wire_capture(false).await;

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
