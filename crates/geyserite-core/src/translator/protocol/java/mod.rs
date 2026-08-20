//! Java → Bedrock packet translators
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java
//!
//! These translators convert packets sent by the Java server
//! into equivalent Bedrock Edition packets to send to the Bedrock client.
//!
//! Total: ~118 translators to port
//! Ported: 118 translators

pub mod add_entity;
pub mod award_stats;
pub mod block_destruction;
pub mod block_event;
pub mod block_update;
pub mod code_of_conduct;
pub mod entity;
pub mod inventory;
pub mod level;
pub mod scoreboard;
pub mod section_blocks_update;
pub mod set_entity_data;
pub mod animate;
pub mod change_difficulty;
pub mod chunk_batch_finished;
pub mod clear_titles;
pub mod damage_event;
pub mod disconnect;
pub mod disguised_chat;
pub mod entity_event;
pub mod explode;
pub mod forget_level_chunk;
pub mod game_event;
pub mod hurt_animation;
pub mod initialize_border;
pub mod keep_alive;
pub mod level_chunk_with_light;
pub mod level_event;
pub mod level_particles;
pub mod login;
pub mod low_disk_space_warning;
pub mod move_entity_pos;
pub mod move_entity_pos_rot;
pub mod move_entity_rot;
pub mod ping;
pub mod player_abilities;
pub mod player_combat_kill;
pub mod player_info_remove;
pub mod player_info_update;
pub mod player_look_at;
pub mod player_position;
pub mod player_rotation;
pub mod remove_entities;
pub mod remove_mob_effect;
pub mod respawn;
pub mod rotate_head;
pub mod set_action_bar_text;
pub mod set_border_center;
pub mod set_border_lerp_size;
pub mod set_border_size;
pub mod set_border_warning_delay;
pub mod set_border_warning_distance;
pub mod set_camera;
pub mod set_chunk_cache_center;
pub mod set_chunk_cache_radius;
pub mod set_default_spawn_position;
pub mod set_entity_link;
pub mod set_entity_motion;
pub mod set_equipment;
pub mod set_experience;
pub mod set_health;
pub mod set_held_slot;
pub mod set_subtitle_text;
pub mod set_time;
pub mod sound;
pub mod stop_sound;
pub mod set_title_text;
pub mod set_titles_animation;
pub mod system_chat;
pub mod teleport_entity;
pub mod ticking_state;
pub mod ticking_step;
pub mod transfer_packet;
pub mod update_attributes;
pub mod update_mob_effect;
pub mod update_tags;
pub mod set_passengers;
pub mod block_entity_data;
pub mod take_item_entity;
pub mod boss_event;
pub mod sound_entity;
pub mod player_chat;
pub mod entity_position_sync;
pub mod open_sign_editor;
pub mod cooldown;
pub mod custom_payload;
pub mod finish_configuration;
pub mod login_finished;
pub mod recipe_book_add;
pub mod recipe_book_remove;
pub mod select_advancements_tab;
pub mod select_known_packs;
pub mod server_links;
pub mod start_configuration;
pub mod update_advancements;
pub mod block_changed_ack;
pub mod clear_dialog;
pub mod commands;
pub mod cookie_request;
pub mod map_item_data;
pub mod move_minecart;
pub mod move_vehicle;
pub mod registry_data;
pub mod resource_pack_push;
pub mod show_dialogue_configuration;
pub mod show_dialog_game;
pub mod store_cookie;
pub mod tracked_waypoint;
pub mod update_enabled_features;
pub mod update_recipes;

pub use add_entity::JavaAddEntityTranslator;
pub use award_stats::{
    ClientboundAwardStatsPacket, JavaAwardStatsTranslator, Statistic, StatisticCategory,
};
pub use code_of_conduct::{ClientboundCodeOfConductPacket, JavaCodeOfConductTranslator};
pub use block_destruction::{
    BlockBreakStage, ClientboundBlockDestructionPacket, JavaBlockDestructionTranslator,
};
pub use block_event::{ClientboundBlockEventPacket, JavaBlockEventTranslator};
pub use animate::JavaAnimateTranslator;
pub use change_difficulty::JavaChangeDifficultyTranslator;
pub use chunk_batch_finished::JavaChunkBatchFinishedTranslator;
pub use clear_titles::JavaClearTitlesTranslator;
pub use damage_event::JavaDamageEventTranslator;
pub use disconnect::JavaDisconnectTranslator;
pub use disguised_chat::JavaDisguisedChatTranslator;
pub use entity_event::JavaEntityEventTranslator;
pub use explode::{ClientboundExplodePacket, JavaExplodeTranslator};
pub use forget_level_chunk::JavaForgetLevelChunkTranslator;
pub use game_event::{JavaGameEventTranslator, GameEvent, GameEventPacket, JavaGameMode, WinGameValue};
pub use hurt_animation::JavaHurtAnimationTranslator;
pub use initialize_border::JavaInitializeBorderTranslator;
pub use keep_alive::JavaKeepAliveTranslator;
pub use level_chunk_with_light::JavaLevelChunkWithLightTranslator;
pub use level_event::{ClientboundLevelEventPacket, JavaLevelEventTranslator, LevelEvent};
pub use level_particles::{
    ClientboundLevelParticlesPacket, JavaLevelParticlesTranslator, ParticleType,
};
pub use login::JavaLoginTranslator;
pub use low_disk_space_warning::{
    ClientboundLowDiskSpaceWarningPacket, JavaLowDiskSpaceWarningTranslator,
};
pub use move_entity_pos::JavaMoveEntityPosTranslator;
pub use move_entity_pos_rot::JavaMoveEntityPosRotTranslator;
pub use move_entity_rot::JavaMoveEntityRotTranslator;
pub use ping::JavaPingTranslator;
pub use player_abilities::JavaPlayerAbilitiesTranslator;
pub use player_combat_kill::JavaPlayerCombatKillTranslator;
pub use player_info_remove::JavaPlayerInfoRemoveTranslator;
pub use player_info_update::JavaPlayerInfoUpdateTranslator;
pub use player_look_at::JavaPlayerLookAtTranslator;
pub use player_position::JavaPlayerPositionTranslator;
pub use player_rotation::JavaPlayerRotationTranslator;
pub use remove_entities::JavaRemoveEntitiesTranslator;
pub use remove_mob_effect::JavaRemoveMobEffectTranslator;
pub use respawn::JavaRespawnTranslator;
pub use rotate_head::JavaRotateHeadTranslator;
pub use set_action_bar_text::JavaSetActionBarTextTranslator;
pub use set_border_center::JavaSetBorderCenterTranslator;
pub use set_border_lerp_size::JavaSetBorderLerpSizeTranslator;
pub use set_border_size::JavaSetBorderSizeTranslator;
pub use set_border_warning_delay::JavaSetBorderWarningDelayTranslator;
pub use set_border_warning_distance::JavaSetBorderWarningDistanceTranslator;
pub use set_camera::JavaSetCameraTranslator;
pub use set_chunk_cache_center::JavaSetChunkCacheCenterTranslator;
pub use set_chunk_cache_radius::JavaSetChunkCacheRadiusTranslator;
pub use set_default_spawn_position::JavaSetDefaultSpawnPositionTranslator;
pub use set_entity_link::JavaSetEntityLinkTranslator;
pub use set_entity_motion::JavaSetEntityMotionTranslator;
pub use set_equipment::{
    ClientboundSetEquipmentPacket, EquipmentEntryJava, EquipmentSlotJava, ItemStackJava,
    JavaSetEquipmentTranslator,
};
pub use set_experience::JavaSetExperienceTranslator;
pub use set_health::JavaSetHealthTranslator;
pub use set_held_slot::JavaSetHeldSlotTranslator;
pub use set_subtitle_text::JavaSetSubtitleTextTranslator;
pub use set_time::JavaSetTimeTranslator;
pub use sound::JavaSoundTranslator;
pub use stop_sound::JavaStopSoundTranslator;
pub use set_title_text::JavaSetTitleTextTranslator;
pub use set_titles_animation::JavaSetTitlesAnimationTranslator;
pub use system_chat::JavaSystemChatTranslator;
pub use teleport_entity::JavaTeleportEntityTranslator;
pub use ticking_state::JavaTickingStateTranslator;
pub use ticking_step::JavaTickingStepTranslator;
pub use transfer_packet::JavaTransferPacketTranslator;
pub use update_attributes::{
    AttributeModifier, ClientboundUpdateAttributesPacket, JavaAttribute, JavaAttributeType,
    JavaUpdateAttributesTranslator, ModifierOperation,
};
pub use update_mob_effect::JavaUpdateMobEffectTranslator;
pub use update_tags::JavaUpdateTagsTranslator;
pub use set_passengers::{ClientboundSetPassengersPacket, JavaSetPassengersTranslator};
pub use block_entity_data::{ClientboundBlockEntityDataPacket, JavaBlockEntityDataTranslator};
pub use take_item_entity::{ClientboundTakeItemEntityPacket, JavaTakeItemEntityTranslator};
pub use boss_event::{
    BossBarColor, BossBarDivision, BossEventAction, ClientboundBossEventPacket, JavaBossEventTranslator,
};
pub use set_entity_data::{
    ClientboundSetEntityDataPacket, EntityMetadata, JavaSetEntityDataTranslator, MetadataType,
};
pub use block_update::{BlockPosition, ClientboundBlockUpdatePacket, JavaBlockUpdateTranslator};
pub use section_blocks_update::{
    ClientboundSectionBlocksUpdatePacket, JavaSectionBlocksUpdateTranslator,
};
pub use sound_entity::{ClientboundSoundEntityPacket, JavaSoundEntityTranslator};
// Re-export Sound types for convenience
pub use geyserite_protocol_java::data::{Sound, SoundCategory};
pub use player_chat::{
    ChatFilterType, ChatTypeHolder, ClientboundPlayerChatPacket, JavaPlayerChatTranslator,
    MessageSignature,
};
pub use entity_position_sync::{
    ClientboundEntityPositionSyncPacket, JavaEntityPositionSyncTranslator,
};
pub use open_sign_editor::{ClientboundOpenSignEditorPacket, JavaOpenSignEditorTranslator};
pub use cooldown::{ClientboundCooldownPacket, JavaCooldownTranslator};
pub use select_advancements_tab::{
    ClientboundSelectAdvancementsTabPacket, JavaSelectAdvancementsTabTranslator,
};
pub use update_advancements::{
    ClientboundUpdateAdvancementsPacket, JavaAdvancement, JavaAdvancementDisplayData,
    JavaAdvancementType, JavaUpdateAdvancementsTranslator,
};
pub use server_links::{
    ClientboundServerLinksPacket, JavaServerLinksTranslator, ServerLink, ServerLinkType,
};
pub use custom_payload::{ClientboundCustomPayloadPacket, JavaCustomPayloadTranslator};
pub use finish_configuration::{
    ClientboundFinishConfigurationPacket, JavaFinishConfigurationTranslator,
};
pub use start_configuration::{
    ClientboundStartConfigurationPacket, JavaStartConfigurationTranslator,
};
pub use login_finished::{
    ClientboundLoginFinishedPacket, GameProfile, JavaLoginFinishedTranslator,
};
pub use recipe_book_add::{
    ClientboundRecipeBookAddPacket, JavaRecipeBookAddTranslator, RecipeDisplay, RecipeEntry,
};
pub use recipe_book_remove::{ClientboundRecipeBookRemovePacket, JavaRecipeBookRemoveTranslator};
pub use select_known_packs::{
    ClientboundSelectKnownPacksPacket, JavaSelectKnownPacksTranslator, KnownPack,
};
pub use commands::JavaCommandsTranslator;
// Re-export types from geyserite-protocol-java for convenience
pub use geyserite_protocol_java::data::{CommandNode, CommandParser, CommandProperties};
pub use geyserite_protocol_java::packets::ClientboundCommandsPacket;
pub use registry_data::{
    ClientboundRegistryDataPacket, JavaRegistryDataTranslator, RegistryEntry,
};
pub use update_recipes::{
    ClientboundUpdateRecipesPacket, ItemCost, JavaUpdateRecipesTranslator, RecipeInput,
    RecipeSlotDisplay, SelectableRecipe,
};
pub use resource_pack_push::{
    ClientboundResourcePackPushPacket, JavaResourcePackPushTranslator, ResourcePackStatus,
};
pub use block_changed_ack::{ClientboundBlockChangedAckPacket, JavaBlockChangedAckTranslator};
pub use clear_dialog::{ClientboundClearDialogPacket, JavaClearDialogTranslator};
pub use cookie_request::{ClientboundCookieRequestPacket, JavaCookieRequestTranslator};
pub use store_cookie::{ClientboundStoreCookiePacket, JavaStoreCookieTranslator};
pub use map_item_data::{
    ClientboundMapItemDataPacket, JavaMapItemDataTranslator, MapData, MapIcon, MapIconType,
};
pub use move_minecart::{ClientboundMoveMinecartPacket, JavaMoveMinecartTranslator, MinecartStep};
pub use move_vehicle::{ClientboundMoveVehiclePacket, JavaMoveVehicleTranslator};
pub use show_dialog_game::{
    ClientboundShowDialogGamePacket, DialogData, DialogButtonData, JavaShowDialogGameTranslator,
};
pub use show_dialogue_configuration::{
    ClientboundShowDialogConfigurationPacket, JavaShowDialogueConfigurationTranslator,
};
pub use tracked_waypoint::{
    ClientboundTrackedWaypointPacket, JavaTrackedWaypointTranslator, WaypointData, WaypointIcon,
    WaypointIdentity, WaypointPayload,
};
pub use update_enabled_features::{
    features, ClientboundUpdateEnabledFeaturesPacket, JavaUpdateEnabledFeaturesTranslator,
};

// Scoreboard translators
pub use scoreboard::{
    ClientboundResetScorePacket, ClientboundSetDisplayObjectivePacket,
    ClientboundSetObjectivePacket, ClientboundSetPlayerTeamPacket, ClientboundSetScorePacket,
    JavaResetScoreTranslator, JavaSetDisplayObjectiveTranslator, JavaSetObjectiveTranslator,
    JavaSetPlayerTeamTranslator, JavaSetScoreTranslator, ObjectiveAction, TeamAction,
};

// Inventory packet translators
pub use inventory::{
    container_properties, ClientboundContainerClosePacket, ClientboundContainerSetContentPacket,
    ClientboundContainerSetDataPacket, ClientboundContainerSetSlotPacket,
    ClientboundMerchantOffersPacket, ClientboundMountScreenOpenPacket, ClientboundOpenBookPacket,
    ClientboundOpenScreenPacket, ClientboundSetCursorItemPacket,
    ClientboundSetPlayerInventoryPacket, CursorItemStack, Hand, InventoryItemStack,
    JavaContainerCloseTranslator, JavaContainerSetContentTranslator, JavaContainerSetDataTranslator,
    JavaContainerSetSlotTranslator, JavaMerchantOffersTranslator,
    JavaMountScreenOpenTranslator, JavaOpenBookTranslator, JavaOpenScreenTranslator,
    JavaSetCursorItemTranslator, JavaSetPlayerInventoryTranslator, TradeItemStack, VillagerItemCost,
    VillagerTrade, HORSE_ARMORS, NAUTILUS_ARMORS,
};
