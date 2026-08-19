//! Bedrock → Java packet translators
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock
//!
//! These translators convert packets sent by the Bedrock client
//! into equivalent Java Edition packets to send to the Java server.
//!
//! Total: 36 translators to port
//! Ported: 36 translators
//!
//! BedrockEmoteListTranslator was removed (Geyser@864c62cdd): emotes are now
//! server-authoritative and the client's EmoteListPacket is ignored entirely.

pub mod animate;
pub mod block_entity_data;
pub mod block_pick_request;
pub mod book_edit;
pub mod command_block_update;
pub mod command_request;
pub mod container_close;
pub mod emote;
pub mod entity_event;
pub mod entity_pick_request;
pub mod filter_text;
pub mod interact;
pub mod inventory_transaction;
pub mod item_stack_request;
pub mod lectern_update;
pub mod level_sound_event;
pub mod mob_equipment;
pub mod modal_form_response;
pub mod move_player;
pub mod network_stack_latency;
pub mod packet_violation_warning;
pub mod player_action;
pub mod player_auth_input;
pub mod position_tracking_db_client_request;
pub mod request_chunk_radius;
pub mod request_permissions;
pub mod respawn;
pub mod server_settings_request;
pub mod set_default_game_type;
pub mod set_difficulty;
pub mod set_local_player_as_initialized;
pub mod set_player_game_type;
pub mod set_player_inventory_options;
pub mod show_credits;
pub mod structure_block_update;
pub mod structure_template_data_request;
pub mod text;
pub mod toggle_crafter_slot_request;

// Core translators
pub use animate::BedrockAnimateTranslator;
pub use command_request::BedrockCommandRequestTranslator;
pub use packet_violation_warning::BedrockPacketViolationWarningTranslator;
pub use request_chunk_radius::BedrockRequestChunkRadiusTranslator;
pub use respawn::BedrockRespawnTranslator;
pub use show_credits::BedrockShowCreditsTranslator;
pub use text::BedrockTextTranslator;

// Movement translators
pub use move_player::{
    BedrockMovePlayerTranslator, MoveMode, ServerboundMovePlayerPacket, TeleportCause,
};
pub use player_auth_input::{
    BedrockPlayerAuthInputTranslator, ClientPredictedVehicle, InputFlag, InputMode,
    InteractionMode, PlayerBlockAction, ServerboundPlayerAuthInputPacket,
};

// Action translators
pub use player_action::{
    BedrockPlayerActionTranslator, BlockFace, ServerboundPlayerActionPacket,
};
// Re-export PlayerActionType from bedrock-protocol-rs for convenience
pub use bedrock_protocol_rs::packet::PlayerActionType;
pub use interact::{BedrockInteractTranslator, InteractAction, ServerboundInteractPacket};

// Inventory translators
pub use inventory_transaction::{
    BedrockInventoryTransactionTranslator, ItemReleaseAction, ItemReleaseData, ItemUseAction,
    ItemUseData, ItemUseOnEntityAction, ItemUseOnEntityData, ServerboundInventoryTransactionPacket,
    TransactionAction, TransactionItem, TransactionType,
};
pub use item_stack_request::BedrockItemStackRequestTranslator;
pub use container_close::{
    BedrockContainerCloseTranslator, ContainerType, ServerboundContainerClosePacket,
};
pub use mob_equipment::{
    BedrockMobEquipmentTranslator, ContainerId, ItemData, ServerboundMobEquipmentPacket,
};

// Block/entity interaction translators
pub use block_entity_data::{BedrockBlockEntityDataTranslator, ServerboundBlockEntityDataPacket};
pub use block_pick_request::{BedrockBlockPickRequestTranslator, ServerboundBlockPickRequestPacket};
pub use entity_pick_request::{
    BedrockEntityPickRequestTranslator, ServerboundEntityPickRequestPacket,
};
pub use entity_event::BedrockEntityEventTranslator;

// Book/text translators
pub use book_edit::{BedrockBookEditTranslator, ServerboundBookEditAction, ServerboundBookEditPacket};
pub use filter_text::{BedrockFilterTextTranslator, ServerboundFilterTextPacket};
pub use lectern_update::{BedrockLecternUpdateTranslator, ServerboundLecternUpdatePacket};

// Command block/structure translators
pub use command_block_update::{
    BedrockCommandBlockMode, BedrockCommandBlockUpdateTranslator, ServerboundCommandBlockUpdatePacket,
};
pub use structure_block_update::{
    BedrockStructureBlockUpdateTranslator, ServerboundStructureBlockUpdatePacket, StructureAnimationMode,
    StructureMirror, StructureMode, StructureRotation, StructureSettings,
};
pub use structure_template_data_request::{
    BedrockStructureTemplateDataRequestTranslator, ServerboundStructureTemplateDataRequestPacket,
    StructureTemplateRequestType,
};

// Emote/sound translators
pub use emote::BedrockEmoteTranslator;
pub use level_sound_event::BedrockLevelSoundEventTranslator;

// Settings/game mode translators
pub use server_settings_request::{
    BedrockServerSettingsRequestTranslator, ServerboundServerSettingsRequestPacket,
};
pub use set_default_game_type::BedrockSetDefaultGameTypeTranslator;
pub use set_difficulty::BedrockSetDifficultyTranslator;
pub use set_player_game_type::BedrockSetPlayerGameTypeTranslator;
pub use set_player_inventory_options::{
    BedrockSetPlayerInventoryOptionsTranslator, InventoryLayout, InventoryLeftTab,
    InventoryRightTab, ServerboundSetPlayerInventoryOptionsPacket,
};

// Initialization/latency translators
pub use set_local_player_as_initialized::{
    BedrockSetLocalPlayerAsInitializedTranslator, ServerboundSetLocalPlayerAsInitializedPacket,
};
pub use network_stack_latency::BedrockNetworkStackLatencyTranslator;

// Form/dialog translators
pub use modal_form_response::BedrockModalFormResponseTranslator;

// Position tracking/crafter translators
pub use position_tracking_db_client_request::BedrockPositionTrackingDbClientRequestTranslator;
pub use toggle_crafter_slot_request::{
    BedrockToggleCrafterSlotRequestTranslator, ServerboundToggleCrafterSlotRequestPacket,
};
