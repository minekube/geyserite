//! Bedrock packet definitions
//!
//! Packets are plain data structs. With the 3-tier serialization system:
//! - Tier 1: `#[since]`/`#[until]` attributes for simple version gating
//! - Tier 2: `#[hook(before)]` for middle insertions
//! - Tier 3: `#[override(since, module)]` for complete rewrites
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/

mod add_entity;
mod add_item_entity;
mod add_painting;
mod add_player;
mod add_volume_entity;
mod adventure_settings;
mod agent_animation;
mod animate;
mod animate_entity;
mod anvil_damage;
mod available_commands;
mod available_entity_identifiers;
mod biome_definition_list;
mod block_pick_request;
mod block_entity_data;
mod block_event;
mod book_edit;
mod boss_event;
mod camera_aim_assist_presets;
mod camera_instruction;
mod camera_presets;
mod camera_shake;
mod change_dimension;
mod chunk_radius_updated;
mod client_cache_blob_status;
mod client_cheat_ability;
mod client_to_server_handshake;
mod clientbound_attribute_layer_sync;
mod clientbound_close_form;
mod clientbound_control_scheme_set;
mod clientbound_data_store;
mod clientbound_debug_renderer;
mod clientbound_map_item_data;
mod command_output;
mod command_block_update;
mod command_request;
mod container_close;
mod container_open;
mod container_registry_cleanup;
mod container_set_data;
mod crafting_data;
mod creative_content;
mod death_info;
mod debug_drawer;
mod dimension_data;
mod disconnect;
mod emote;
mod emote_list;
mod entity_event;
mod entity_pick_request;
mod event;
mod filter_text;
mod game_rules_changed;
mod graphics_parameter_override;
mod interact;
mod inventory_content;
mod inventory_slot;
mod inventory_transaction;
mod item_component;
mod item_descriptor;
mod item_registry;
mod item_stack_request;
mod item_stack_response;
mod lectern_update;
mod level_chunk;
mod level_event;
mod level_event_generic;
mod level_sound_event;
pub mod sound_events;
mod level_sound_event1;
mod level_sound_event2;
mod login;
mod mob_armor_equipment;
mod mob_effect;
mod mob_equipment;
mod modal_form_request;
mod modal_form_response;
mod move_entity_absolute;
mod move_entity_delta;
mod move_player;
mod movement_effect;
mod movement_prediction_sync;
mod network_chunk_publisher_update;
mod network_settings;
mod network_stack_latency;
mod open_sign;
mod packet_violation_warning;
mod photo_info_request;
mod play_sound;
mod play_status;
mod player_action;
mod player_armor_damage;
mod player_auth_input;
mod player_enchant_options;
mod player_fog;
mod player_hotbar;
mod player_list;
mod player_location;
mod player_skin;
mod player_start_item_cooldown;
mod player_update_entity_overrides;
mod position_tracking_db_client_request;
mod position_tracking_db_server_broadcast;
mod refresh_entitlements;
mod remove_entity;
mod remove_objective;
mod remove_volume_entity;
mod request_chunk_radius;
mod request_network_settings;
mod request_permissions;
mod resource_pack_chunk_data;
mod resource_pack_chunk_request;
mod resource_pack_client_response;
mod resource_pack_data_info;
mod resource_pack_stack;
mod resource_packs_info;
mod respawn;
mod script_custom_event;
mod server_player_post_move_position;
mod server_settings_request;
mod server_settings_response;
mod server_to_client_handshake;
mod serverbound_data_store;
mod serverbound_diagnostics;
mod serverbound_pack_setting_change;
mod set_commands_enabled;
mod set_default_game_type;
mod set_difficulty;
mod set_display_objective;
mod set_entity_data;
mod set_entity_link;
mod set_entity_motion;
mod set_hud;
mod set_local_player_as_initialized;
mod set_player_game_type;
mod set_player_inventory_options;
mod set_score;
mod set_scoreboard_identity;
mod set_spawn_position;
mod set_time;
mod set_title;
mod show_credits;
mod show_store_offer;
mod spawn_experience_orb;
mod spawn_particle_effect;
mod start_game;
mod stop_sound;
mod structure_template_data_response;
mod structure_template_data_request;
mod structure_block_update;
mod sub_chunk;
mod sub_chunk_request;
mod sync_entity_property;
mod take_item_entity;
mod text;
mod text_v898;
mod toast_request;
mod toggle_crafter_slot_request;
mod transfer;
mod trim_data;
mod unknown;
mod unlocked_recipes;
mod update_abilities;
mod update_adventure_settings;
mod update_attributes;
mod update_block;
mod update_client_input_locks;
mod update_client_options;
mod update_equip;
mod update_soft_enum;
mod update_sub_chunk_blocks;
mod update_trade;
mod v944_new_packets;
mod v975_v1001_packets;

pub use add_entity::{
    AddEntityPacket, EntityFloatProperty, EntityIntProperty, EntityProperties, SimpleAttributeData,
};
pub use add_item_entity::AddItemEntityPacket;
pub use add_painting::AddPaintingPacket;
pub use add_player::AddPlayerPacket;
pub use add_volume_entity::AddVolumeEntityPacket;
pub use adventure_settings::{
    AdventureSetting, AdventureSettingsPacket, CommandPermission, PlayerPermission,
};
pub use agent_animation::AgentAnimationPacket;
pub use animate::{AnimateAction, AnimatePacket, SwingSource};
pub use animate_entity::AnimateEntityPacket;
pub use anvil_damage::AnvilDamagePacket;
pub use available_commands::{
    AvailableCommandsPacket, CommandData, CommandFlag, CommandOverloadData, CommandParamData,
    CommandPermissionLevel,
};
pub use available_entity_identifiers::AvailableEntityIdentifiersPacket;
pub use biome_definition_list::{
    BiomeCappedSurfaceData, BiomeClimateData, BiomeConditionalTransformationData,
    BiomeConsolidatedFeatureData, BiomeCoordinateData, BiomeDefinitionChunkGenData,
    BiomeDefinitionData, BiomeDefinitionListPacket, BiomeDefinitions, BiomeElementData,
    BiomeLegacyWorldGenRulesData, BiomeMesaSurfaceData, BiomeMountainParamsData,
    BiomeMultinoiseGenRulesData, BiomeNoiseGradientSurfaceData, BiomeOverworldGenRulesData,
    BiomeReplacementData, BiomeScatterParamData, BiomeString, BiomeSurfaceBuilderData,
    BiomeSurfaceMaterialAdjustmentData, BiomeSurfaceMaterialData, BiomeWeightedData,
    BiomeWeightedTemperatureData, IndexedBiomeDefinition, NoiseBlockSpecifier,
};
pub use block_pick_request::BlockPickRequestPacket;
pub use book_edit::{BookEditAction, BookEditPacket};
pub use command_block_update::{CommandBlockMode, CommandBlockUpdatePacket};
pub use entity_pick_request::EntityPickRequestPacket;
pub use block_entity_data::BlockEntityDataPacket;
pub use block_event::BlockEventPacket;
pub use boss_event::{BossEventAction, BossEventPacket};
pub use camera_aim_assist_presets::{
    CameraAimAssistCategories, CameraAimAssistCategory, CameraAimAssistItemSettings,
    CameraAimAssistOperation, CameraAimAssistPresetDefinition, CameraAimAssistPresetsPacket,
    CameraAimAssistPriority,
};
pub use camera_instruction::{
    CameraAttachToEntityInstruction, CameraEase, CameraEaseData, CameraFadeColor,
    CameraFadeInstruction, CameraFadeTimeData, CameraFovInstruction, CameraInstructionPacket,
    CameraSetInstruction, CameraSplineInstruction, CameraSplineType, CameraTargetInstruction,
    SplineRotationOption,
};
pub use camera_presets::{
    CameraAimAssistPreset, CameraAudioListener, CameraPreset, CameraPresetsPacket, ControlScheme,
};
pub use camera_shake::{CameraShakeAction, CameraShakePacket, CameraShakeType};
pub use change_dimension::ChangeDimensionPacket;
pub use chunk_radius_updated::ChunkRadiusUpdatedPacket;
pub use client_cache_blob_status::ClientCacheBlobStatusPacket;
pub use client_cheat_ability::ClientCheatAbilityPacket;
pub use client_to_server_handshake::ClientToServerHandshakePacket;
pub use clientbound_attribute_layer_sync::{
    AttributeLayerData, AttributeLayerSettings, AttributeLayerSyncPayload, AttributeLayerWeight,
    BoolAttributeData, BoolAttributeOperation, ClientboundAttributeLayerSyncPacket, Color255Rgba,
    ColorAttributeData, ColorAttributeOperation, EnvironmentAttributeData, FloatAttributeData,
    FloatAttributeOperation, LayerAttributeData, RemoveEnvironmentAttributesData,
    UpdateAttributeLayerSettingsData, UpdateEnvironmentAttributesData,
};
pub use clientbound_close_form::ClientboundCloseFormPacket;
pub use clientbound_control_scheme_set::ClientboundControlSchemeSetPacket;
pub use clientbound_data_store::ClientboundDataStorePacket;
pub use clientbound_debug_renderer::{
    ClientboundDebugRendererPacket, ClientboundDebugRendererType,
};
pub use clientbound_map_item_data::{
    ClientboundMapItemDataPacket, MapDecoration, MapOrigin, MapTrackedObject, MapTrackedObjectType,
};
pub use command_output::{CommandOutputMessage, CommandOutputPacket, CommandOutputType};
pub use command_request::{CommandOriginData, CommandOriginType, CommandRequestPacket};
pub use container_close::ContainerClosePacket;
pub use container_open::{ContainerOpenPacket, ContainerType};
pub use container_registry_cleanup::ContainerRegistryCleanupPacket;
pub use container_set_data::{brewing_stand, furnace, ContainerSetDataPacket};
pub use crafting_data::{
    ContainerMixData, CraftingDataPacket, CraftingDataType, MaterialReducer, PotionMixData,
    RecipeData, RecipeUnlockingRequirement, UnlockingContext,
};
pub use creative_content::{
    CreativeContentPacket, CreativeItemCategory, CreativeItemData, CreativeItemGroup,
};
pub use death_info::DeathInfoPacket;
pub use debug_drawer::{Color, DebugDrawerPacket, DebugShape, DebugShapeData, DebugShapeType};
pub use dimension_data::{DimensionDataPacket, DimensionDefinition};
pub use disconnect::{DisconnectFailReason, DisconnectPacket};
pub use emote::{EmoteFlag, EmotePacket};
pub use emote_list::EmoteListPacket;
pub use entity_event::{EntityEventPacket, EntityEventType};
pub use event::{EventData, EventDataType, EventPacket};
pub use filter_text::FilterTextPacket;
pub use game_rules_changed::{GameRuleData, GameRuleValue, GameRulesChangedPacket};
pub use graphics_parameter_override::{
    GraphicsOverrideParameterType, GraphicsParameterOverridePacket,
};
pub use interact::{InteractAction, InteractPacket};
pub use inventory_content::{
    ContainerSlotType, FullContainerName, InventoryContentPacket, ItemData,
    BLOCKING_ITEM_IDENTIFIER,
};
pub use inventory_slot::InventorySlotPacket;
pub use inventory_transaction::{
    BlockPosition, InventoryActionData, InventorySource, InventorySourceFlag, InventorySourceType,
    InventoryTransactionPacket, InventoryTransactionType, LegacySetItemSlotData, PredictedResult,
    TriggerType,
};
pub use item_component::{ItemComponentPacket, ItemDefinition, ItemVersion};
pub use item_registry::ItemRegistryPacket;
pub use item_descriptor::{
    read_ingredient, write_ingredient, ItemDescriptor, ItemDescriptorType, ItemDescriptorWithCount,
};
pub use item_stack_request::{
    ItemStackRequest, ItemStackRequestAction, ItemStackRequestActionType, ItemStackRequestPacket,
    ItemStackRequestSlotData, TextProcessingEventOrigin,
};
pub use item_stack_response::{
    ItemStackResponse, ItemStackResponseContainer, ItemStackResponsePacket, ItemStackResponseSlot,
    ItemStackResponseStatus,
};
pub use lectern_update::LecternUpdatePacket;
pub use level_chunk::LevelChunkPacket;
pub use level_event::{level_events, LevelEventPacket};
pub use level_event_generic::LevelEventGenericPacket;
pub use level_sound_event::LevelSoundEventPacket;
pub use level_sound_event1::LevelSoundEvent1Packet;
pub use level_sound_event2::LevelSoundEvent2Packet;
pub use login::{AuthPayload, AuthType, LoginPacket};
pub use mob_armor_equipment::MobArmorEquipmentPacket;
pub use mob_effect::{effects, MobEffectEvent, MobEffectPacket};
pub use mob_equipment::MobEquipmentPacket;
pub use modal_form_request::ModalFormRequestPacket;
pub use modal_form_response::{ModalFormCancelReason, ModalFormResponsePacket};
pub use move_entity_absolute::MoveEntityAbsolutePacket;
pub use move_entity_delta::{MoveEntityDeltaFlag, MoveEntityDeltaPacket};
pub use move_player::{MoveMode, MovePlayerPacket, TeleportationCause};
pub use movement_effect::{MovementEffectPacket, MovementEffectType};
pub use movement_prediction_sync::MovementPredictionSyncPacket;
pub use network_chunk_publisher_update::{BlockPos, ChunkPos, NetworkChunkPublisherUpdatePacket};
pub use network_settings::{NetworkSettingsPacket, PacketCompressionAlgorithm};
pub use network_stack_latency::NetworkStackLatencyPacket;
pub use open_sign::OpenSignPacket;
pub use packet_violation_warning::{
    PacketViolationWarningPacket, ViolationSeverity, ViolationType,
};
pub use photo_info_request::PhotoInfoRequestPacket;
pub use play_sound::PlaySoundPacket;
pub use play_status::{PlayStatus, PlayStatusPacket};
pub use player_action::{PlayerActionPacket, PlayerActionType};
pub use player_armor_damage::{PlayerArmorDamageFlag, PlayerArmorDamagePacket};
pub use player_auth_input::{
    ClientPlayMode, InputInteractionModel, InputMode, ItemUseTransaction, ItemUseTriggerType,
    PlayerAuthInputData, PlayerAuthInputPacket, PlayerBlockActionData,
};
pub use player_enchant_options::{EnchantData, EnchantOptionData, PlayerEnchantOptionsPacket};
pub use player_fog::PlayerFogPacket;
pub use player_hotbar::{ContainerId, PlayerHotbarPacket};
pub use player_list::{
    AnimationData as PlayerListAnimationData, PersonaPieceData as PlayerListPersonaPieceData,
    BUILD_PLATFORM_UNKNOWN,
    PersonaPieceTintData as PlayerListPersonaPieceTintData, PlayerListAction, PlayerListEntry,
    PlayerListPacket, SerializedSkin as PlayerListSkin,
};
pub use player_location::{PlayerLocationPacket, PlayerLocationType};
pub use player_skin::{
    AnimatedTextureType, AnimationData, AnimationExpressionType, ImageData, PersonaPieceData,
    PersonaPieceTintData, PlayerSkinPacket, SerializedSkin,
};
pub use player_start_item_cooldown::PlayerStartItemCooldownPacket;
pub use player_update_entity_overrides::{PlayerUpdateEntityOverrideType, PlayerUpdateEntityOverridesPacket};
pub use position_tracking_db_client_request::{
    PositionTrackingAction, PositionTrackingDBClientRequestPacket,
};
pub use position_tracking_db_server_broadcast::{
    BroadcastAction, PositionTrackingDBServerBroadcastPacket,
};
pub use refresh_entitlements::RefreshEntitlementsPacket;
pub use remove_entity::RemoveEntityPacket;
pub use remove_objective::RemoveObjectivePacket;
pub use remove_volume_entity::RemoveVolumeEntityPacket;
pub use request_chunk_radius::RequestChunkRadiusPacket;
pub use request_network_settings::RequestNetworkSettingsPacket;
pub use request_permissions::{RequestPermissionsPacket, RequestPlayerPermission};
pub use resource_pack_chunk_data::ResourcePackChunkDataPacket;
pub use resource_pack_chunk_request::ResourcePackChunkRequestPacket;
pub use resource_pack_client_response::{ResourcePackClientResponsePacket, ResourcePackResponse};
pub use resource_pack_data_info::{ResourcePackDataInfoPacket, ResourcePackType};
pub use resource_pack_stack::{
    ExperimentData as StackExperimentData, ResourcePackStackEntry, ResourcePackStackPacket,
};
pub use resource_packs_info::{ResourcePackEntry, ResourcePacksInfoPacket};
pub use respawn::{RespawnPacket, RespawnState};
pub use script_custom_event::ScriptCustomEventPacket;
pub use server_player_post_move_position::ServerPlayerPostMovePositionPacket;
pub use server_settings_request::ServerSettingsRequestPacket;
pub use server_settings_response::ServerSettingsResponsePacket;
pub use server_to_client_handshake::ServerToClientHandshakePacket;
pub use serverbound_data_store::ServerboundDataStorePacket;
pub use serverbound_diagnostics::{
    EntityDiagnosticTimingInfo, MemoryCategory, MemoryCategoryCounter,
    ServerboundDiagnosticsPacket, SystemCategory, SystemDiagnosticTimingInfo,
    WhiskerScopeDataSummary,
};
pub use serverbound_pack_setting_change::{PackSettingValue, ServerboundPackSettingChangePacket};
pub use set_commands_enabled::SetCommandsEnabledPacket;
pub use set_default_game_type::SetDefaultGameTypePacket;
pub use set_difficulty::{Difficulty, SetDifficultyPacket};
pub use set_display_objective::SetDisplayObjectivePacket;
pub use set_entity_data::SetEntityDataPacket;
pub use set_entity_link::{EntityLinkData, EntityLinkType, SetEntityLinkPacket};
pub use set_entity_motion::SetEntityMotionPacket;
pub use set_hud::{HudElement, HudVisibility, SetHudPacket};
pub use set_local_player_as_initialized::SetLocalPlayerAsInitializedPacket;
pub use set_player_game_type::SetPlayerGameTypePacket;
pub use set_player_inventory_options::{
    InventoryLayout, InventoryTabLeft, InventoryTabRight, SetPlayerInventoryOptionsPacket,
};
pub use set_score::{ScoreAction, ScoreInfo, ScorerType, SetScorePacket};
pub use set_scoreboard_identity::{SetScoreboardIdentityAction, SetScoreboardIdentityEntry, SetScoreboardIdentityPacket};
pub use set_spawn_position::{SetSpawnPositionPacket, SpawnType};
pub use set_time::SetTimePacket;
pub use set_title::{SetTitlePacket, TitleType};
pub use show_credits::{CreditsStatus, ShowCreditsPacket};
pub use show_store_offer::{ShowStoreOfferPacket, StoreOfferRedirectType};
pub use spawn_experience_orb::SpawnExperienceOrbPacket;
pub use spawn_particle_effect::SpawnParticleEffectPacket;
pub use start_game::{
    AuthoritativeMovementMode, BlockPropertyData, ChatRestrictionLevel, EduSharedUriResource,
    ExperimentData, GamePublishSetting, GameType, PlayerPermission as StartGamePlayerPermission,
    SpawnBiomeType, StartGamePacket,
};
pub use stop_sound::StopSoundPacket;
pub use structure_template_data_response::{
    StructureTemplateDataResponsePacket, StructureTemplateResponseType,
};
pub use structure_template_data_request::StructureTemplateDataRequestPacket;
pub use structure_block_update::StructureBlockUpdatePacket;
pub use sub_chunk::{HeightMapDataType, SubChunkData, SubChunkPacket, SubChunkRequestResult};
pub use sub_chunk_request::{SubChunkOffset, SubChunkRequestPacket};
pub use sync_entity_property::SyncEntityPropertyPacket;
pub use take_item_entity::TakeItemEntityPacket;
pub use text::{TextFormatType, TextPacket, TextType};
pub use toast_request::ToastRequestPacket;
pub use toggle_crafter_slot_request::ToggleCrafterSlotRequestPacket;
pub use transfer::TransferPacket;
pub use trim_data::{TrimDataPacket, TrimMaterial, TrimPattern};
pub use unknown::UnknownPacket;
pub use unlocked_recipes::{UnlockedRecipesAction, UnlockedRecipesPacket};
pub use update_abilities::{
    Ability, AbilityCommandPermission, AbilityLayer, AbilityLayerType, AbilityPlayerPermission,
    UpdateAbilitiesPacket,
};
pub use update_adventure_settings::UpdateAdventureSettingsPacket;
pub use update_attributes::{
    AttributeData, AttributeModifierData, AttributeOperation, UpdateAttributesPacket,
};
pub use update_block::{UpdateBlockFlag, UpdateBlockPacket};
pub use update_client_input_locks::{input_locks, UpdateClientInputLocksPacket};
pub use update_client_options::{GraphicsMode, UpdateClientOptionsPacket};
pub use update_equip::UpdateEquipPacket;
pub use update_soft_enum::{
    CommandEnumConstraint, CommandEnumData, SoftEnumUpdateType, UpdateSoftEnumPacket,
};
pub use update_sub_chunk_blocks::{
    BlockChangeMessageType, SubChunkBlockChangeEntry, UpdateSubChunkBlocksPacket,
};
pub use update_trade::{TradeContainerType, UpdateTradePacket};
pub use v944_new_packets::{
    DataDrivenScreenCloseReason, LocatorBarAction, LocatorBarPacket, LocatorBarPayload,
    LocatorBarWaypoint, LocatorBarWorldPosition, PartyChangedPacket, PartyInfo,
    ResourcePacksReadyForValidationPacket, ServerboundDataDrivenScreenClosedPacket,
};
pub use v975_v1001_packets::{
    ClientStoreEntrypointConfiguration, ClientboundUpdateSoundDataPacket,
    PartyDestinationCookieResponsePacket, PartyDestinationIntent, PresenceConfiguration,
    SendPartyDestinationCookiePacket, ServerPresenceInfoPacket, ServerStoreInfoPacket,
};

use crate::types::ProtocolError;
use bytes::{Bytes, BytesMut};
use std::any::Any;

/// Trait for all Bedrock packets
///
/// Unlike CloudburstMC/Protocol where packets implement BedrockPacketHandler,
/// we use this simpler trait that just identifies packet types.
///
/// Note: This trait is dyn-compatible (object-safe). For cloning, use the
/// specific packet type directly.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/BedrockPacket.java
pub trait BedrockPacket: Send + Sync {
    /// Returns the packet type identifier
    fn packet_type(&self) -> BedrockPacketType;

    /// Downcast to Any for type checking (immutable)
    fn as_any(&self) -> &dyn Any;

    /// Downcast to Any for type checking (mutable)
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Packet type enumeration
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/BedrockPacketType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum BedrockPacketType {
    // Login sequence (1-10)
    Login = 1,
    PlayStatus = 2,
    ServerToClientHandshake = 3,
    ClientToServerHandshake = 4,
    Disconnect = 5,
    ResourcePacksInfo = 6,
    ResourcePackStack = 7,
    ResourcePackClientResponse = 8,
    Text = 9,
    SetTime = 10,

    // Game packets (11-50)
    StartGame = 11,
    AddPlayer = 12,
    AddEntity = 13,
    RemoveEntity = 14,
    AddItemEntity = 15,
    TakeItemEntity = 17,
    MoveEntityAbsolute = 18,
    MovePlayer = 19,
    UpdateBlock = 21,
    LevelEvent = 25,
    EntityEvent = 27,
    MobEffect = 28,
    UpdateAttributes = 29,
    InventoryTransaction = 30,
    MobEquipment = 31,
    MobArmorEquipment = 32,
    Interact = 33,
    PlayerAction = 36,
    SetEntityData = 39,
    SetEntityMotion = 40,
    SetEntityLink = 41,
    SetHealth = 42,
    SetSpawnPosition = 43,
    Animate = 44,
    Respawn = 45,
    ContainerOpen = 46,
    ContainerClose = 47,
    InventoryContent = 49,
    InventorySlot = 50,
    ContainerSetData = 51,

    // More packets (52-100)
    CraftingData = 52,
    AdventureSettings = 55,
    BlockEntityData = 56,
    LevelChunk = 58,
    SetCommandsEnabled = 59,
    SetDifficulty = 60,
    ChangeDimension = 61,
    SetPlayerGameType = 62,
    PlayerList = 63,
    RequestChunkRadius = 69,
    ChunkRadiusUpdated = 70,
    GameRulesChanged = 72,
    BossEvent = 74,
    ShowCredits = 75,
    AvailableCommands = 76,
    CommandRequest = 77,
    CommandOutput = 79,

    // Sound and UI (80-100)
    ResourcePackDataInfo = 82,
    ResourcePackChunkData = 83,
    ResourcePackChunkRequest = 84,
    Transfer = 85,
    PlaySound = 86,
    StopSound = 87,
    SetTitle = 88,
    PlayerSkin = 93,
    ModalFormRequest = 100,
    ModalFormResponse = 101,

    // Server settings (102-103)
    ServerSettingsRequest = 102,
    ServerSettingsResponse = 103,

    // Scoreboard (106-120)
    RemoveObjective = 106,
    SetDisplayObjective = 107,
    SetScore = 108,
    SetScoreboardIdentity = 112,
    SetLocalPlayerAsInitialized = 113,
    NetworkStackLatency = 115,
    BiomeDefinitionList = 122,

    // Emote and misc (130-160)
    ClientCacheBlobStatus = 135,
    Emote = 138,
    NetworkSettings = 143,
    PlayerAuthInput = 144,
    PlayerEnchantOptions = 146,
    EmoteList = 152,
    PositionTrackingDBClientRequest = 154,
    PacketViolationWarning = 156,
    AnimateEntity = 158,

    // Camera and misc (150-200)
    CameraShake = 159,
    UpdateSubChunkBlocks = 172,
    PlayerStartItemCooldown = 176,
    DeathInfo = 189,
    RequestNetworkSettings = 193,

    // Map packets
    ClientboundMapItemData = 67,

    // Data store packets (v897+)
    ClientboundDataStore = 330,
    ServerboundDataStore = 332,

    // v800+ packets
    ServerboundDiagnostics = 315,
    MovementPredictionSync = 322,
    UpdateClientOptions = 323,
    PlayerLocation = 326,
    ClientboundControlSchemeSet = 327,
    DebugDrawer = 328,

    // v944+ packets
    ClientboundAttributeLayerSync = 345,
    ResourcePacksReadyForValidation = 340,
    LocatorBar = 341,
    PartyChanged = 342,
    ServerboundDataDrivenScreenClosed = 343,
    ServerStoreInfo = 346,
    ServerPresenceInfo = 347,
    ClientboundUpdateSoundData = 348,
    SendPartyDestinationCookie = 349,
    PartyDestinationCookieResponse = 350,

    // Unknown/Other
    Unknown = 0xFFFF,
}

/// Trait for packets with version-aware serialization
///
/// This trait is automatically implemented by the `#[derive(BedrockPacket)]` macro.
/// It provides version-specific serialization and deserialization.
///
/// ## Example
///
/// ```ignore
/// use bedrock_protocol_macros::BedrockPacket;
///
/// #[derive(BedrockPacket, Debug, Clone, Default)]
/// #[packet(id = 44)]
/// pub struct AnimatePacket {
///     pub action: VarInt,
///     pub runtime_entity_id: VarLong,
///
///     #[since(859)]
///     pub data: f32,
/// }
/// ```
pub trait VersionedPacket: Sized {
    /// Get the packet ID
    fn packet_id() -> u32;

    /// Serialize this packet for a specific protocol version
    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError>;

    /// Deserialize this packet from a specific protocol version
    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError>;
}
