//! Java (downstream) packet handler - handles packets from Java server
//!
//! Ported from: org/geysermc/geyser/session/GeyserSession.java (packet dispatch)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/GeyserSession.java
//!
//! This module handles packets received from the Java server and dispatches
//! them to the appropriate translators for conversion to Bedrock format.
//!
//! Packet IDs are looked up from the MINECRAFT_CODEC registry, not hardcoded.
//!
//! Note: This is a Rust-specific design. Java Geyser dispatches packets via
//! MCProtocolLib's Session.callPacketReceived() which triggers registered handlers.

use std::sync::Arc;

use bytes::Bytes;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::clientbound::ClientboundTrackedWaypointPacket as JavaWireTrackedWaypointPacket;
use geyserite_protocol_java::packets::clientbound::WaypointData as JavaWireWaypointData;
use geyserite_protocol_java::packets::clientbound::WaypointOperation as JavaWireWaypointOperation;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use geyserite_protocol_java::MINECRAFT_CODEC;
use tracing::{debug, warn};

use crate::session::cache::WaypointOperation;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::translator::protocol::java::{
    GameEvent, GameEventPacket, JavaGameMode, WinGameValue,
    ClientboundTrackedWaypointPacket, WaypointData, WaypointIcon, WaypointIdentity, WaypointPayload,
    JavaAddEntityTranslator,
    JavaAnimateTranslator,
    JavaAwardStatsTranslator,
    JavaBlockChangedAckTranslator,
    JavaBlockDestructionTranslator,
    JavaBlockEntityDataTranslator,
    JavaBlockEventTranslator,
    JavaBlockUpdateTranslator,
    JavaBossEventTranslator,
    JavaChangeDifficultyTranslator,
    JavaChunkBatchFinishedTranslator,
    JavaClearTitlesTranslator,
    JavaCommandsTranslator,
    JavaCooldownTranslator,
    JavaCustomPayloadTranslator,
    JavaDamageEventTranslator,
    JavaEntityPositionSyncTranslator,
    JavaLevelEventTranslator,
    JavaLevelParticlesTranslator,
    JavaDisconnectTranslator,
    JavaDisguisedChatTranslator,
    JavaEntityEventTranslator,
    JavaExplodeTranslator,
    JavaForgetLevelChunkTranslator,
    JavaGameEventTranslator,
    JavaHurtAnimationTranslator,
    JavaInitializeBorderTranslator,
    JavaKeepAliveTranslator,
    JavaLoginTranslator,
    JavaLowDiskSpaceWarningTranslator,
    JavaMapItemDataTranslator,
    JavaMoveEntityPosRotTranslator,
    JavaMoveEntityPosTranslator,
    JavaMoveEntityRotTranslator,
    JavaMoveMinecartTranslator,
    JavaMoveVehicleTranslator,
    JavaOpenSignEditorTranslator,
    JavaPingTranslator,
    JavaPlayerAbilitiesTranslator,
    JavaPlayerChatTranslator,
    JavaPlayerCombatKillTranslator,
    JavaPlayerInfoRemoveTranslator,
    JavaPlayerInfoUpdateTranslator,
    JavaPlayerLookAtTranslator,
    JavaPlayerPositionTranslator,
    JavaPlayerRotationTranslator,
    JavaRemoveEntitiesTranslator,
    JavaRemoveMobEffectTranslator,
    JavaRespawnTranslator,
    JavaRotateHeadTranslator,
    JavaSectionBlocksUpdateTranslator,
    JavaSetActionBarTextTranslator,
    JavaSetEntityDataTranslator,
    JavaSetEquipmentTranslator,
    JavaSetPassengersTranslator,
    JavaSetBorderCenterTranslator,
    JavaSetBorderLerpSizeTranslator,
    JavaSetBorderSizeTranslator,
    JavaSetBorderWarningDelayTranslator,
    JavaSetBorderWarningDistanceTranslator,
    JavaSetCameraTranslator,
    JavaSetChunkCacheCenterTranslator,
    JavaSetChunkCacheRadiusTranslator,
    JavaSetDefaultSpawnPositionTranslator,
    JavaSetEntityLinkTranslator,
    JavaSetEntityMotionTranslator,
    JavaSetExperienceTranslator,
    JavaSetHealthTranslator,
    JavaSetHeldSlotTranslator,
    JavaSetSubtitleTextTranslator,
    JavaSetTimeTranslator,
    JavaSetTitleTextTranslator,
    JavaSetTitlesAnimationTranslator,
    JavaSoundEntityTranslator,
    JavaSoundTranslator,
    JavaStopSoundTranslator,
    JavaSystemChatTranslator,
    JavaResourcePackPushTranslator,
    JavaSelectAdvancementsTabTranslator,
    JavaTakeItemEntityTranslator,
    JavaTeleportEntityTranslator,
    JavaTickingStateTranslator,
    JavaTickingStepTranslator,
    JavaTrackedWaypointTranslator,
    JavaTransferPacketTranslator,
    JavaUpdateAttributesTranslator,
    JavaUpdateMobEffectTranslator,
    JavaUpdateTagsTranslator,
    JavaStartConfigurationTranslator,
    JavaClearDialogTranslator,
    JavaShowDialogGameTranslator,
    JavaRecipeBookAddTranslator,
    JavaRecipeBookRemoveTranslator,
    JavaUpdateAdvancementsTranslator,
    JavaUpdateRecipesTranslator,
};
use crate::translator::protocol::java::scoreboard::{
    JavaResetScoreTranslator,
    JavaSetDisplayObjectiveTranslator,
    JavaSetObjectiveTranslator,
    JavaSetPlayerTeamTranslator,
    JavaSetScoreTranslator,
};
use crate::translator::protocol::java::inventory::{
    JavaContainerCloseTranslator,
    JavaContainerSetContentTranslator,
    JavaContainerSetDataTranslator,
    JavaContainerSetSlotTranslator,
    JavaMerchantOffersTranslator,
    JavaMountScreenOpenTranslator,
    JavaOpenBookTranslator,
    JavaOpenScreenTranslator,
    JavaSetCursorItemTranslator,
    JavaSetPlayerInventoryTranslator,
};

/// Handles packets from the Java server
///
/// Based on Java's various Java packet handlers.
/// Decodes raw packets and dispatches them to translators.
pub struct JavaPacketHandler {
    /// The session this handler is for
    session: Arc<GeyserSession>,
}

impl JavaPacketHandler {
    /// Create a new Java packet handler for a session
    pub fn new(session: Arc<GeyserSession>) -> Self {
        Self { session }
    }

    /// Handle a received raw packet from the Java server
    ///
    /// Decodes the packet and dispatches to the appropriate translator.
    /// Packet IDs are looked up from the MINECRAFT_CODEC registry.
    pub fn handle_packet(&self, packet: &RawPacket) {
        let id = packet.id;
        let mut data = packet.data.clone();

        tracing::trace!("[JAVA RECV] PacketID={id} (0x{id:02X}) DataLen={}", data.len());

        // Capture packet if recording enabled
        #[cfg(feature = "packet-capture")]
        if let Some(recorder) = self.session.packet_recorder() {
            let packet_name = format!("JavaPacket_{:#x}", id);
            recorder.record_java_ingress(
                id as u32,
                &packet_name,
                "Game", // Java packets in this handler are all Game state
                &data,
            );
        }

        // Get the registry for the GAME state
        let registry = match MINECRAFT_CODEC.get_registry(ProtocolState::Game) {
            Some(r) => r,
            None => {
                warn!("No registry for GAME state");
                return;
            }
        };

        // Dispatch based on packet ID
        // We compare against registered packet IDs from the codec
        //
        // ID 0 = Delimiter (Bundle marker) - empty packet, just ignore it
        if id == 0 {
            // Bundle delimiter - no payload, no action needed
            return;
        } else if Some(id) == registry.get_clientbound_id::<ClientboundAddEntityPacket>() {
            self.handle_add_entity(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundAnimatePacket>() {
            self.handle_animate(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundAwardStatsPacket>() {
            self.handle_award_stats(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundBlockChangedAckPacket>() {
            self.handle_block_changed_ack(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundBlockDestructionPacket>() {
            self.handle_block_destruction(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundKeepAlivePacket>() {
            self.handle_keep_alive(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLoginPacket>() {
            self.handle_login(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMapItemDataPacket>() {
            self.handle_map_item_data(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPingPacket>() {
            self.handle_ping(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundChangeDifficultyPacket>() {
            self.handle_change_difficulty(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundChunkBatchFinishedPacket>() {
            self.handle_chunk_batch_finished(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundChunkBatchStartPacket>() {
            self.handle_chunk_batch_start(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSystemChatPacket>() {
            self.handle_system_chat(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundDisconnectPacket>() {
            self.handle_disconnect(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundExplodePacket>() {
            self.handle_explode(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundForgetLevelChunkPacket>() {
            self.handle_forget_level_chunk(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLevelChunkWithLightPacket>() {
            tracing::info!("[PACKET DEBUG] LevelChunkWithLight packet ID={} (0x{:02X}), data_len={}", id, id, data.len());
            self.handle_level_chunk_with_light(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundGameEventPacket>() {
            self.handle_game_event(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundTickingStatePacket>() {
            self.handle_ticking_state(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundTickingStepPacket>() {
            self.handle_ticking_step(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetTimePacket>() {
            self.handle_set_time(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundRespawnPacket>() {
            self.handle_respawn(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerAbilitiesPacket>() {
            self.handle_player_abilities(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerChatPacket>() {
            self.handle_player_chat(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerPositionPacket>() {
            self.handle_player_position(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerRotationPacket>() {
            self.handle_player_rotation(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundRecipeBookAddPacket>() {
            self.handle_recipe_book_add(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundRecipeBookRemovePacket>() {
            self.handle_recipe_book_remove(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMoveEntityPosPacket>() {
            self.handle_move_entity_pos(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMoveEntityPosRotPacket>() {
            self.handle_move_entity_pos_rot(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMoveMinecartPacket>() {
            self.handle_move_minecart(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMoveEntityRotPacket>() {
            self.handle_move_entity_rot(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMoveVehiclePacket>() {
            self.handle_move_vehicle(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetEntityMotionPacket>() {
            self.handle_set_entity_motion(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetExperiencePacket>() {
            self.handle_set_experience(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetHealthPacket>() {
            self.handle_set_health(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetHeldSlotPacket>() {
            self.handle_set_held_slot(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundRemoveEntitiesPacket>() {
            self.handle_remove_entities(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundRemoveMobEffectPacket>() {
            self.handle_remove_mob_effect(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundUpdateMobEffectPacket>() {
            self.handle_update_mob_effect(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundUpdateRecipesPacket>() {
            self.handle_update_recipes(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetTitleTextPacket>() {
            self.handle_set_title_text(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetSubtitleTextPacket>() {
            self.handle_set_subtitle_text(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetActionBarTextPacket>() {
            self.handle_set_action_bar_text(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetCameraPacket>() {
            self.handle_set_camera(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetChunkCacheCenterPacket>() {
            self.handle_set_chunk_cache_center(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetChunkCacheRadiusPacket>() {
            self.handle_set_chunk_cache_radius(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetDefaultSpawnPositionPacket>() {
            self.handle_set_default_spawn_position(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetTitlesAnimationPacket>() {
            self.handle_set_titles_animation(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundClearTitlesPacket>() {
            self.handle_clear_titles(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerInfoUpdatePacket>() {
            self.handle_player_info_update(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerInfoRemovePacket>() {
            self.handle_player_info_remove(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundRotateHeadPacket>() {
            self.handle_rotate_head(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundDisguisedChatPacket>() {
            self.handle_disguised_chat(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundEntityEventPacket>() {
            self.handle_entity_event(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundHurtAnimationPacket>() {
            self.handle_hurt_animation(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundDamageEventPacket>() {
            self.handle_damage_event(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerCombatKillPacket>() {
            self.handle_player_combat_kill(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundInitializeBorderPacket>() {
            self.handle_initialize_border(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetBorderCenterPacket>() {
            self.handle_set_border_center(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetBorderLerpSizePacket>() {
            self.handle_set_border_lerp_size(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetBorderSizePacket>() {
            self.handle_set_border_size(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetBorderWarningDelayPacket>() {
            self.handle_set_border_warning_delay(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetBorderWarningDistancePacket>() {
            self.handle_set_border_warning_distance(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundUpdateTagsPacket>() {
            self.handle_update_tags(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSoundEntityPacket>() {
            self.handle_sound_entity(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSoundPacket>() {
            self.handle_sound(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundStopSoundPacket>() {
            self.handle_stop_sound(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerLookAtPacket>() {
            self.handle_player_look_at(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetEntityLinkPacket>() {
            self.handle_set_entity_link(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundTeleportEntityPacket>() {
            self.handle_teleport_entity(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundTransferPacket>() {
            self.handle_transfer(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundUpdateAdvancementsPacket>() {
            self.handle_update_advancements(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundBlockUpdatePacket>() {
            self.handle_block_update(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundBlockEntityDataPacket>() {
            self.handle_block_entity_data(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundBlockEventPacket>() {
            self.handle_block_event(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundBossEventPacket>() {
            self.handle_boss_event(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLevelEventPacket>() {
            self.handle_level_event(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLevelParticlesPacket>() {
            self.handle_level_particles(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundEntityPositionSyncPacket>() {
            self.handle_entity_position_sync(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSectionBlocksUpdatePacket>() {
            self.handle_section_blocks_update(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetEntityDataPacket>() {
            self.handle_set_entity_data(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetEquipmentPacket>() {
            self.handle_set_equipment(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetPassengersPacket>() {
            self.handle_set_passengers(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundTakeItemEntityPacket>() {
            self.handle_take_item_entity(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundContainerClosePacket>() {
            self.handle_container_close(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundContainerSetContentPacket>() {
            self.handle_container_set_content(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundContainerSetSlotPacket>() {
            self.handle_container_set_slot(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundCooldownPacket>() {
            self.handle_cooldown(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundCustomPayloadPacket>() {
            self.handle_custom_payload(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundOpenScreenPacket>() {
            self.handle_open_screen(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundOpenSignEditorPacket>() {
            self.handle_open_sign_editor(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundUpdateAttributesPacket>() {
            self.handle_update_attributes(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundResetScorePacket>() {
            self.handle_reset_score(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetDisplayObjectivePacket>() {
            self.handle_set_display_objective(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetObjectivePacket>() {
            self.handle_set_objective(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetScorePacket>() {
            self.handle_set_score(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetPlayerTeamPacket>() {
            self.handle_set_player_team(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundResourcePackPushPacket>() {
            self.handle_resource_pack_push(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSelectAdvancementsTabPacket>() {
            self.handle_select_advancements_tab(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundCommandsPacket>() {
            self.handle_commands(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundContainerSetDataPacket>() {
            self.handle_container_set_data(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundOpenBookPacket>() {
            self.handle_open_book(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetCursorItemPacket>() {
            self.handle_set_cursor_item(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetPlayerInventoryPacket>() {
            self.handle_set_player_inventory(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundStartConfigurationPacket>() {
            self.handle_start_configuration(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMountScreenOpenPacket>() {
            self.handle_mount_screen_open(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMerchantOffersPacket>() {
            self.handle_merchant_offers(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundClearDialogPacket>() {
            self.handle_clear_dialog(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundShowDialogGamePacket>() {
            self.handle_show_dialog_game(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<JavaWireTrackedWaypointPacket>() {
            self.handle_tracked_waypoint(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLowDiskSpaceWarningPacket>() {
            self.handle_low_disk_space_warning(&mut data);
        } else {
            // Unknown or unhandled packet
            tracing::debug!("[JAVA HANDLER] Unhandled Java packet ID: 0x{:02X} ({})", id, id);
        }
    }

    // === Packet handlers ===

    fn handle_add_entity(&self, data: &mut Bytes) {
        tracing::info!("[JAVA HANDLER] handle_add_entity called with {} bytes", data.len());
        match ClientboundAddEntityPacket::deserialize(data) {
            Ok(pkt) => {
                tracing::info!("[JAVA HANDLER] AddEntity deserialized: entity_id={}, type={}", pkt.entity_id, pkt.entity_type);
                JavaAddEntityTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode AddEntity packet: {}", e),
        }
    }

    fn handle_keep_alive(&self, data: &mut Bytes) {
        match ClientboundKeepAlivePacket::deserialize(data) {
            Ok(pkt) => JavaKeepAliveTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode KeepAlive packet: {}", e),
        }
    }

    fn handle_login(&self, data: &mut Bytes) {
        match ClientboundLoginPacket::deserialize(data) {
            Ok(pkt) => JavaLoginTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Login packet: {}", e),
        }
    }

    fn handle_map_item_data(&self, data: &mut Bytes) {
        match ClientboundMapItemDataPacket::deserialize(data) {
            Ok(pkt) => JavaMapItemDataTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode MapItemData packet: {}", e),
        }
    }

    fn handle_ping(&self, data: &mut Bytes) {
        match ClientboundPingPacket::deserialize(data) {
            Ok(pkt) => JavaPingTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Ping packet: {}", e),
        }
    }

    fn handle_change_difficulty(&self, data: &mut Bytes) {
        match ClientboundChangeDifficultyPacket::deserialize(data) {
            Ok(pkt) => JavaChangeDifficultyTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ChangeDifficulty packet: {}", e),
        }
    }

    fn handle_system_chat(&self, data: &mut Bytes) {
        match ClientboundSystemChatPacket::deserialize(data) {
            Ok(pkt) => JavaSystemChatTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SystemChat packet: {}", e),
        }
    }

    fn handle_disconnect(&self, data: &mut Bytes) {
        match ClientboundDisconnectPacket::deserialize(data) {
            Ok(pkt) => JavaDisconnectTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Disconnect packet: {}", e),
        }
    }

    fn handle_game_event(&self, data: &mut Bytes) {
        match ClientboundGameEventPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol packet to translator's expected format
                // Event types from Java: https://wiki.vg/Protocol#Game_Event
                let event = match pkt.event {
                    0 => GameEvent::NoRespawnBlockAvailable,
                    1 => GameEvent::StopRaining,
                    2 => GameEvent::StartRaining,
                    3 => {
                        // Change game mode
                        let mode = match pkt.value as u8 {
                            0 => JavaGameMode::Survival,
                            1 => JavaGameMode::Creative,
                            2 => JavaGameMode::Adventure,
                            3 => JavaGameMode::Spectator,
                            _ => {
                                warn!("Unknown game mode: {}", pkt.value);
                                return;
                            }
                        };
                        GameEvent::ChangeGameMode(mode)
                    }
                    4 => {
                        // Win game (credits)
                        let value = if pkt.value == 0.0 {
                            WinGameValue::SeenBefore
                        } else {
                            WinGameValue::FirstTime
                        };
                        GameEvent::WinGame(value)
                    }
                    7 => GameEvent::RainLevelChange(pkt.value),
                    8 => GameEvent::ThunderLevelChange(pkt.value),
                    10 => GameEvent::ElderGuardianEffect,
                    11 => GameEvent::ImmediateRespawn(pkt.value != 0.0),
                    // Event 5 = demo, 6 = arrow hit player, 9 = play pufferfish sting sound
                    6 => GameEvent::ArrowHitSound,
                    _ => {
                        debug!("Unhandled game event type: {}", pkt.event);
                        return;
                    }
                };

                let game_event_packet = GameEventPacket { event };
                JavaGameEventTranslator.translate(&self.session, game_event_packet);
            }
            Err(e) => warn!("Failed to decode GameEvent packet: {}", e),
        }
    }

    fn handle_ticking_state(&self, data: &mut Bytes) {
        match ClientboundTickingStatePacket::deserialize(data) {
            Ok(pkt) => JavaTickingStateTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode TickingState packet: {}", e),
        }
    }

    fn handle_ticking_step(&self, data: &mut Bytes) {
        match ClientboundTickingStepPacket::deserialize(data) {
            Ok(pkt) => JavaTickingStepTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode TickingStep packet: {}", e),
        }
    }

    fn handle_set_time(&self, data: &mut Bytes) {
        match ClientboundSetTimePacket::deserialize(data) {
            Ok(pkt) => JavaSetTimeTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetTime packet: {}", e),
        }
    }

    fn handle_respawn(&self, data: &mut Bytes) {
        match ClientboundRespawnPacket::deserialize(data) {
            Ok(pkt) => JavaRespawnTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Respawn packet: {}", e),
        }
    }

    fn handle_player_abilities(&self, data: &mut Bytes) {
        match ClientboundPlayerAbilitiesPacket::deserialize(data) {
            Ok(pkt) => JavaPlayerAbilitiesTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode PlayerAbilities packet: {}", e),
        }
    }

    fn handle_player_chat(&self, data: &mut Bytes) {
        match ClientboundPlayerChatPacket::deserialize(data) {
            Ok(pkt) => JavaPlayerChatTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode PlayerChat packet: {}", e),
        }
    }

    fn handle_player_position(&self, data: &mut Bytes) {
        match ClientboundPlayerPositionPacket::deserialize(data) {
            Ok(pkt) => {
                let entity = self.session.player_entity();
                let cur = entity.position();
                tracing::info!(
                    "[JAVA-POSITION] id={} raw=({:.2}, {:.2}, {:.2}) flags=0x{:X} entity_eye=({:.2}, {:.2}, {:.2}) delta=({:.6}, {:.6}, {:.6})",
                    pkt.id, pkt.position.x, pkt.position.y, pkt.position.z,
                    pkt.relatives.flags,
                    cur.x, cur.y, cur.z,
                    pkt.delta_movement.x, pkt.delta_movement.y, pkt.delta_movement.z
                );
                JavaPlayerPositionTranslator.translate(&self.session, pkt);
            },
            Err(e) => warn!("Failed to decode PlayerPosition packet: {}", e),
        }
    }

    fn handle_player_rotation(&self, data: &mut Bytes) {
        match ClientboundPlayerRotationPacket::deserialize(data) {
            Ok(pkt) => JavaPlayerRotationTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode PlayerRotation packet: {}", e),
        }
    }

    fn handle_move_entity_pos(&self, data: &mut Bytes) {
        match ClientboundMoveEntityPosPacket::deserialize(data) {
            Ok(pkt) => JavaMoveEntityPosTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode MoveEntityPos packet: {}", e),
        }
    }

    fn handle_move_entity_pos_rot(&self, data: &mut Bytes) {
        match ClientboundMoveEntityPosRotPacket::deserialize(data) {
            Ok(pkt) => JavaMoveEntityPosRotTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode MoveEntityPosRot packet: {}", e),
        }
    }

    fn handle_move_minecart(&self, data: &mut Bytes) {
        match ClientboundMoveMinecartPacket::deserialize(data) {
            Ok(pkt) => JavaMoveMinecartTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode MoveMinecart packet: {}", e),
        }
    }

    fn handle_move_entity_rot(&self, data: &mut Bytes) {
        match ClientboundMoveEntityRotPacket::deserialize(data) {
            Ok(pkt) => JavaMoveEntityRotTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode MoveEntityRot packet: {}", e),
        }
    }

    fn handle_move_vehicle(&self, data: &mut Bytes) {
        match ClientboundMoveVehiclePacket::deserialize(data) {
            Ok(pkt) => JavaMoveVehicleTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode MoveVehicle packet: {}", e),
        }
    }

    fn handle_set_entity_motion(&self, data: &mut Bytes) {
        match ClientboundSetEntityMotionPacket::deserialize(data) {
            Ok(pkt) => JavaSetEntityMotionTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetEntityMotion packet: {}", e),
        }
    }

    fn handle_set_experience(&self, data: &mut Bytes) {
        match ClientboundSetExperiencePacket::deserialize(data) {
            Ok(pkt) => JavaSetExperienceTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetExperience packet: {}", e),
        }
    }

    fn handle_set_health(&self, data: &mut Bytes) {
        match ClientboundSetHealthPacket::deserialize(data) {
            Ok(pkt) => JavaSetHealthTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetHealth packet: {}", e),
        }
    }

    fn handle_set_held_slot(&self, data: &mut Bytes) {
        match ClientboundSetHeldSlotPacket::deserialize(data) {
            Ok(pkt) => JavaSetHeldSlotTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetHeldSlot packet: {}", e),
        }
    }

    fn handle_remove_entities(&self, data: &mut Bytes) {
        match ClientboundRemoveEntitiesPacket::deserialize(data) {
            Ok(pkt) => JavaRemoveEntitiesTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode RemoveEntities packet: {}", e),
        }
    }

    fn handle_remove_mob_effect(&self, data: &mut Bytes) {
        match ClientboundRemoveMobEffectPacket::deserialize(data) {
            Ok(pkt) => JavaRemoveMobEffectTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode RemoveMobEffect packet: {}", e),
        }
    }

    fn handle_update_mob_effect(&self, data: &mut Bytes) {
        match ClientboundUpdateMobEffectPacket::deserialize(data) {
            Ok(pkt) => JavaUpdateMobEffectTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode UpdateMobEffect packet: {}", e),
        }
    }

    fn handle_set_title_text(&self, data: &mut Bytes) {
        match ClientboundSetTitleTextPacket::deserialize(data) {
            Ok(pkt) => JavaSetTitleTextTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetTitleText packet: {}", e),
        }
    }

    fn handle_set_subtitle_text(&self, data: &mut Bytes) {
        match ClientboundSetSubtitleTextPacket::deserialize(data) {
            Ok(pkt) => JavaSetSubtitleTextTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetSubtitleText packet: {}", e),
        }
    }

    fn handle_set_action_bar_text(&self, data: &mut Bytes) {
        match ClientboundSetActionBarTextPacket::deserialize(data) {
            Ok(pkt) => JavaSetActionBarTextTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetActionBarText packet: {}", e),
        }
    }

    fn handle_set_titles_animation(&self, data: &mut Bytes) {
        match ClientboundSetTitlesAnimationPacket::deserialize(data) {
            Ok(pkt) => JavaSetTitlesAnimationTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetTitlesAnimation packet: {}", e),
        }
    }

    fn handle_clear_titles(&self, data: &mut Bytes) {
        match ClientboundClearTitlesPacket::deserialize(data) {
            Ok(pkt) => JavaClearTitlesTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ClearTitles packet: {}", e),
        }
    }

    // === Chunk-related packet handlers ===

    fn handle_chunk_batch_finished(&self, data: &mut Bytes) {
        match ClientboundChunkBatchFinishedPacket::deserialize(data) {
            Ok(pkt) => {
                tracing::info!("[CHUNK BATCH] Batch finished, size={}", pkt.batch_size);
                JavaChunkBatchFinishedTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode ChunkBatchFinished packet: {}", e),
        }
    }

    fn handle_chunk_batch_start(&self, data: &mut Bytes) {
        match ClientboundChunkBatchStartPacket::deserialize(data) {
            Ok(_pkt) => {
                tracing::info!("[CHUNK BATCH] Batch started");
            }
            Err(e) => warn!("Failed to decode ChunkBatchStart packet: {}", e),
        }
    }

    fn handle_explode(&self, data: &mut Bytes) {
        match ClientboundExplodePacket::deserialize(data) {
            Ok(pkt) => JavaExplodeTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Explode packet: {}", e),
        }
    }

    fn handle_forget_level_chunk(&self, data: &mut Bytes) {
        match ClientboundForgetLevelChunkPacket::deserialize(data) {
            Ok(pkt) => JavaForgetLevelChunkTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ForgetLevelChunk packet: {}", e),
        }
    }

    fn handle_level_chunk_with_light(&self, data: &mut Bytes) {
        tracing::debug!("[CHUNK HANDLER] handle_level_chunk_with_light called");
        match ClientboundLevelChunkWithLightPacket::deserialize(data) {
            Ok(pkt) => {
                tracing::debug!("[CHUNK HANDLER] Received chunk packet for ({}, {}) with {} bytes of chunk data",
                    pkt.x, pkt.z, pkt.chunk_data.len());
                use crate::level::bedrock_dimension::BedrockDimension;
                use crate::registry::BlockRegistries;
                use crate::session::cache::ChunkPosition;
                use crate::translator::protocol::java::level_chunk_with_light::JavaLevelChunkWithLightTranslator;
                use std::collections::HashSet;

                // Get dimension info
                let bedrock_dim = self.session.bedrock_dimension();
                let dimension = match bedrock_dim {
                    0 => BedrockDimension::OVERWORLD,
                    1 => BedrockDimension::THE_NETHER,
                    2 => BedrockDimension::THE_END,
                    _ => BedrockDimension::OVERWORLD,
                };

                let chunk_height = (dimension.height >> 4) as usize;
                let chunk_min_y = dimension.min_y;

                // Try to get block mappings
                let block_mappings = match BlockRegistries::get_default_mappings() {
                    Some(m) => m,
                    None => {
                        // Block mappings not loaded yet - just cache position
                        let position = ChunkPosition::new(pkt.x, pkt.z);
                        let cached_chunk = crate::session::cache::CachedChunk::new(position, chunk_height);
                        self.session.chunk_cache().write().add_chunk(cached_chunk);
                        debug!("Received chunk ({}, {}) - block registry not loaded", pkt.x, pkt.z);
                        return;
                    }
                };

                // Get waterlogged blocks set
                let waterlogged_blocks: HashSet<i32> = BlockRegistries::waterlogged_states()
                    .iter_keys()
                    .into_iter()
                    .collect();

                // Biome lookup: Java biome registry ID -> Bedrock biome ID
                // Uses the RegistryCache which was populated during the configuration phase
                // from the server's registry data. This maps biome identifiers like
                // "minecraft:plains" to their corresponding Bedrock biome IDs.
                let registry_cache = self.session.registry_cache().read();
                let biome_lookup = |java_id: i32| -> i32 {
                    registry_cache.bedrock_biome_id(java_id)
                };

                // Translate the chunk
                if let Some((section_count, chunk_data)) = JavaLevelChunkWithLightTranslator::translate_chunk(
                    pkt.x,
                    pkt.z,
                    &pkt.chunk_data,
                    chunk_height,
                    chunk_min_y,
                    &block_mappings,
                    &dimension,
                    &waterlogged_blocks,
                    biome_lookup,
                    &pkt.block_entities,
                ) {
                    // Send chunk to Bedrock client
                    let level_chunk = bedrock_protocol_rs::packet::LevelChunkPacket::new(
                        pkt.x,
                        pkt.z,
                        bedrock_dim,
                        section_count,
                        chunk_data,
                    );

                    self.session.send_packet(&level_chunk);

                    // Update chunk cache
                    let position = ChunkPosition::new(pkt.x, pkt.z);
                    let cached_chunk = crate::session::cache::CachedChunk::new(position, chunk_height);
                    self.session.chunk_cache().write().add_chunk(cached_chunk);

                    tracing::info!("[CHUNK] Translated and sent chunk ({}, {}) with {} sections", pkt.x, pkt.z, section_count);

                    // NOTE: Do NOT send ChunkBatchReceived here - wait for ChunkBatchFinished from server
                    // Sending it prematurely may confuse the server's chunk batch state machine.
                } else {
                    tracing::warn!("[CHUNK] Failed to translate chunk ({}, {})", pkt.x, pkt.z);
                }
            }
            Err(e) => warn!("Failed to decode LevelChunkWithLight packet: {}", e),
        }
    }

    fn handle_set_camera(&self, data: &mut Bytes) {
        match ClientboundSetCameraPacket::deserialize(data) {
            Ok(pkt) => JavaSetCameraTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetCamera packet: {}", e),
        }
    }

    fn handle_set_chunk_cache_center(&self, data: &mut Bytes) {
        match ClientboundSetChunkCacheCenterPacket::deserialize(data) {
            Ok(pkt) => JavaSetChunkCacheCenterTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetChunkCacheCenter packet: {}", e),
        }
    }

    fn handle_set_chunk_cache_radius(&self, data: &mut Bytes) {
        match ClientboundSetChunkCacheRadiusPacket::deserialize(data) {
            Ok(pkt) => JavaSetChunkCacheRadiusTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetChunkCacheRadius packet: {}", e),
        }
    }

    fn handle_set_default_spawn_position(&self, data: &mut Bytes) {
        match ClientboundSetDefaultSpawnPositionPacket::deserialize(data) {
            Ok(pkt) => JavaSetDefaultSpawnPositionTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetDefaultSpawnPosition packet: {}", e),
        }
    }

    // === Player info packet handlers ===

    fn handle_player_info_update(&self, data: &mut Bytes) {
        match ClientboundPlayerInfoUpdatePacket::deserialize(data) {
            Ok(pkt) => JavaPlayerInfoUpdateTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode PlayerInfoUpdate packet: {}", e),
        }
    }

    fn handle_player_info_remove(&self, data: &mut Bytes) {
        match ClientboundPlayerInfoRemovePacket::deserialize(data) {
            Ok(pkt) => JavaPlayerInfoRemoveTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode PlayerInfoRemove packet: {}", e),
        }
    }

    // === Entity event packet handlers ===

    fn handle_rotate_head(&self, data: &mut Bytes) {
        match ClientboundRotateHeadPacket::deserialize(data) {
            Ok(pkt) => JavaRotateHeadTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode RotateHead packet: {}", e),
        }
    }

    fn handle_disguised_chat(&self, data: &mut Bytes) {
        match ClientboundDisguisedChatPacket::deserialize(data) {
            Ok(pkt) => JavaDisguisedChatTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode DisguisedChat packet: {}", e),
        }
    }

    fn handle_entity_event(&self, data: &mut Bytes) {
        match ClientboundEntityEventPacket::deserialize(data) {
            Ok(pkt) => JavaEntityEventTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode EntityEvent packet: {}", e),
        }
    }

    fn handle_hurt_animation(&self, data: &mut Bytes) {
        match ClientboundHurtAnimationPacket::deserialize(data) {
            Ok(pkt) => JavaHurtAnimationTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode HurtAnimation packet: {}", e),
        }
    }

    fn handle_animate(&self, data: &mut Bytes) {
        match ClientboundAnimatePacket::deserialize(data) {
            Ok(pkt) => JavaAnimateTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Animate packet: {}", e),
        }
    }

    fn handle_block_destruction(&self, data: &mut Bytes) {
        match ClientboundBlockDestructionPacket::deserialize(data) {
            Ok(pkt) => JavaBlockDestructionTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode BlockDestruction packet: {}", e),
        }
    }

    fn handle_damage_event(&self, data: &mut Bytes) {
        match ClientboundDamageEventPacket::deserialize(data) {
            Ok(pkt) => JavaDamageEventTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode DamageEvent packet: {}", e),
        }
    }

    fn handle_player_combat_kill(&self, data: &mut Bytes) {
        match ClientboundPlayerCombatKillPacket::deserialize(data) {
            Ok(pkt) => JavaPlayerCombatKillTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode PlayerCombatKill packet: {}", e),
        }
    }

    // === World border packet handlers ===

    fn handle_initialize_border(&self, data: &mut Bytes) {
        match ClientboundInitializeBorderPacket::deserialize(data) {
            Ok(pkt) => JavaInitializeBorderTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode InitializeBorder packet: {}", e),
        }
    }

    fn handle_set_border_center(&self, data: &mut Bytes) {
        match ClientboundSetBorderCenterPacket::deserialize(data) {
            Ok(pkt) => JavaSetBorderCenterTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetBorderCenter packet: {}", e),
        }
    }

    fn handle_set_border_lerp_size(&self, data: &mut Bytes) {
        match ClientboundSetBorderLerpSizePacket::deserialize(data) {
            Ok(pkt) => JavaSetBorderLerpSizeTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetBorderLerpSize packet: {}", e),
        }
    }

    fn handle_set_border_size(&self, data: &mut Bytes) {
        match ClientboundSetBorderSizePacket::deserialize(data) {
            Ok(pkt) => JavaSetBorderSizeTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetBorderSize packet: {}", e),
        }
    }

    fn handle_set_border_warning_delay(&self, data: &mut Bytes) {
        match ClientboundSetBorderWarningDelayPacket::deserialize(data) {
            Ok(pkt) => JavaSetBorderWarningDelayTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetBorderWarningDelay packet: {}", e),
        }
    }

    fn handle_set_border_warning_distance(&self, data: &mut Bytes) {
        match ClientboundSetBorderWarningDistancePacket::deserialize(data) {
            Ok(pkt) => JavaSetBorderWarningDistanceTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetBorderWarningDistance packet: {}", e),
        }
    }

    // === Tag packet handlers ===

    fn handle_update_tags(&self, data: &mut Bytes) {
        match ClientboundUpdateTagsPacket::deserialize(data) {
            Ok(pkt) => JavaUpdateTagsTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode UpdateTags packet: {}", e),
        }
    }

    /// Decode `ClientboundTrackedWaypointPacket` off the wire and convert it into the
    /// `geyserite-core`-domain waypoint types before handing off to
    /// `JavaTrackedWaypointTranslator`.
    ///
    /// Ported from: JavaTrackedWaypointTranslator.translate() -
    /// MCProtocolLib decodes directly into `TrackedWaypoint`/`WaypointData` records; here the
    /// wire-level struct (`geyserite_protocol_java`) is decoded first, then mapped 1:1 onto the
    /// translator's input types (`crate::translator::protocol::java::tracked_waypoint`).
    fn handle_tracked_waypoint(&self, data: &mut Bytes) {
        match JavaWireTrackedWaypointPacket::deserialize(data) {
            Ok(pkt) => {
                let identity = match pkt.uuid {
                    Some(uuid) => WaypointIdentity::Uuid(uuid),
                    None => WaypointIdentity::Id(pkt.id.unwrap_or_default()),
                };

                let payload = match pkt.data {
                    JavaWireWaypointData::Empty => None,
                    JavaWireWaypointData::Vec3i { x, y, z } => {
                        Some(WaypointPayload::Vec3i { x, y, z })
                    }
                    JavaWireWaypointData::Chunk { chunk_x, chunk_z } => {
                        Some(WaypointPayload::Chunk { chunk_x, chunk_z })
                    }
                    JavaWireWaypointData::Azimuth { angle } => {
                        Some(WaypointPayload::Azimuth { angle })
                    }
                };

                let operation = match pkt.operation {
                    JavaWireWaypointOperation::Track => WaypointOperation::Track,
                    JavaWireWaypointOperation::Untrack => WaypointOperation::Untrack,
                    JavaWireWaypointOperation::Update => WaypointOperation::Update,
                };

                let core_packet = ClientboundTrackedWaypointPacket {
                    operation,
                    waypoint: WaypointData {
                        identity,
                        icon: WaypointIcon { color: pkt.icon.color },
                        payload,
                    },
                };

                JavaTrackedWaypointTranslator.translate(&self.session, core_packet);
            }
            Err(e) => warn!("Failed to decode TrackedWaypoint packet: {}", e),
        }
    }

    fn handle_sound_entity(&self, data: &mut Bytes) {
        match ClientboundSoundEntityPacket::deserialize(data) {
            Ok(pkt) => JavaSoundEntityTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SoundEntity packet: {}", e),
        }
    }

    fn handle_sound(&self, data: &mut Bytes) {
        match ClientboundSoundPacket::deserialize(data) {
            Ok(pkt) => JavaSoundTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Sound packet: {}", e),
        }
    }

    fn handle_stop_sound(&self, data: &mut Bytes) {
        match ClientboundStopSoundPacket::deserialize(data) {
            Ok(pkt) => JavaStopSoundTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode StopSound packet: {}", e),
        }
    }

    fn handle_player_look_at(&self, data: &mut Bytes) {
        match ClientboundPlayerLookAtPacket::deserialize(data) {
            Ok(pkt) => JavaPlayerLookAtTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode PlayerLookAt packet: {}", e),
        }
    }

    fn handle_set_entity_link(&self, data: &mut Bytes) {
        match ClientboundSetEntityLinkPacket::deserialize(data) {
            Ok(pkt) => JavaSetEntityLinkTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetEntityLink packet: {}", e),
        }
    }

    fn handle_teleport_entity(&self, data: &mut Bytes) {
        match ClientboundTeleportEntityPacket::deserialize(data) {
            Ok(pkt) => JavaTeleportEntityTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode TeleportEntity packet: {}", e),
        }
    }

    fn handle_transfer(&self, data: &mut Bytes) {
        match ClientboundTransferPacket::deserialize(data) {
            Ok(pkt) => JavaTransferPacketTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Transfer packet: {}", e),
        }
    }

    // === Block update packet handlers ===

    fn handle_block_update(&self, data: &mut Bytes) {
        match ClientboundBlockUpdatePacket::deserialize(data) {
            Ok(pkt) => JavaBlockUpdateTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode BlockUpdate packet: {}", e),
        }
    }

    fn handle_block_entity_data(&self, data: &mut Bytes) {
        match ClientboundBlockEntityDataPacket::deserialize(data) {
            Ok(pkt) => JavaBlockEntityDataTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode BlockEntityData packet: {}", e),
        }
    }

    fn handle_block_event(&self, data: &mut Bytes) {
        match ClientboundBlockEventPacket::deserialize(data) {
            Ok(pkt) => JavaBlockEventTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode BlockEvent packet: {}", e),
        }
    }

    fn handle_section_blocks_update(&self, data: &mut Bytes) {
        match ClientboundSectionBlocksUpdatePacket::deserialize(data) {
            Ok(pkt) => JavaSectionBlocksUpdateTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SectionBlocksUpdate packet: {}", e),
        }
    }

    fn handle_set_entity_data(&self, data: &mut Bytes) {
        match ClientboundSetEntityDataPacket::deserialize(data) {
            Ok(pkt) => JavaSetEntityDataTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetEntityData packet: {}", e),
        }
    }

    fn handle_set_equipment(&self, data: &mut Bytes) {
        match ClientboundSetEquipmentPacket::deserialize(data) {
            Ok(pkt) => JavaSetEquipmentTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetEquipment packet: {}", e),
        }
    }

    fn handle_set_passengers(&self, data: &mut Bytes) {
        match ClientboundSetPassengersPacket::deserialize(data) {
            Ok(pkt) => JavaSetPassengersTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetPassengers packet: {}", e),
        }
    }

    fn handle_take_item_entity(&self, data: &mut Bytes) {
        match ClientboundTakeItemEntityPacket::deserialize(data) {
            Ok(pkt) => JavaTakeItemEntityTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode TakeItemEntity packet: {}", e),
        }
    }

    fn handle_container_close(&self, data: &mut Bytes) {
        match ClientboundContainerClosePacket::deserialize(data) {
            Ok(pkt) => JavaContainerCloseTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ContainerClose packet: {}", e),
        }
    }

    fn handle_container_set_content(&self, data: &mut Bytes) {
        match ClientboundContainerSetContentPacket::deserialize(data) {
            Ok(pkt) => JavaContainerSetContentTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ContainerSetContent packet: {}", e),
        }
    }

    fn handle_container_set_slot(&self, data: &mut Bytes) {
        match ClientboundContainerSetSlotPacket::deserialize(data) {
            Ok(pkt) => {
                JavaContainerSetSlotTranslator.translate(&self.session, pkt);
            }
            Err(e) => warn!("Failed to decode ContainerSetSlot packet: {}", e),
        }
    }

    fn handle_open_screen(&self, data: &mut Bytes) {
        match ClientboundOpenScreenPacket::deserialize(data) {
            Ok(pkt) => JavaOpenScreenTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode OpenScreen packet: {}", e),
        }
    }

    fn handle_open_sign_editor(&self, data: &mut Bytes) {
        match ClientboundOpenSignEditorPacket::deserialize(data) {
            Ok(pkt) => JavaOpenSignEditorTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode OpenSignEditor packet: {}", e),
        }
    }

    fn handle_cooldown(&self, data: &mut Bytes) {
        match ClientboundCooldownPacket::deserialize(data) {
            Ok(pkt) => JavaCooldownTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Cooldown packet: {}", e),
        }
    }

    fn handle_low_disk_space_warning(&self, data: &mut Bytes) {
        match ClientboundLowDiskSpaceWarningPacket::deserialize(data) {
            Ok(pkt) => JavaLowDiskSpaceWarningTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode LowDiskSpaceWarning packet: {}", e),
        }
    }

    fn handle_custom_payload(&self, data: &mut Bytes) {
        match ClientboundCustomPayloadPacket::deserialize(data) {
            Ok(pkt) => JavaCustomPayloadTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode CustomPayload packet: {}", e),
        }
    }

    fn handle_boss_event(&self, data: &mut Bytes) {
        match ClientboundBossEventPacket::deserialize(data) {
            Ok(pkt) => JavaBossEventTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode BossEvent packet: {}", e),
        }
    }

    fn handle_level_event(&self, data: &mut Bytes) {
        match ClientboundLevelEventPacket::deserialize(data) {
            Ok(pkt) => JavaLevelEventTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode LevelEvent packet: {}", e),
        }
    }

    fn handle_level_particles(&self, data: &mut Bytes) {
        match ClientboundLevelParticlesPacket::deserialize(data) {
            Ok(pkt) => JavaLevelParticlesTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode LevelParticles packet: {}", e),
        }
    }

    fn handle_entity_position_sync(&self, data: &mut Bytes) {
        match ClientboundEntityPositionSyncPacket::deserialize(data) {
            Ok(pkt) => JavaEntityPositionSyncTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode EntityPositionSync packet: {}", e),
        }
    }

    fn handle_update_attributes(&self, data: &mut Bytes) {
        match ClientboundUpdateAttributesPacket::deserialize(data) {
            Ok(pkt) => JavaUpdateAttributesTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode UpdateAttributes packet: {}", e),
        }
    }

    // === Scoreboard packet handlers ===

    fn handle_reset_score(&self, data: &mut Bytes) {
        match ClientboundResetScorePacket::deserialize(data) {
            Ok(pkt) => JavaResetScoreTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ResetScore packet: {}", e),
        }
    }

    fn handle_set_display_objective(&self, data: &mut Bytes) {
        match ClientboundSetDisplayObjectivePacket::deserialize(data) {
            Ok(pkt) => JavaSetDisplayObjectiveTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetDisplayObjective packet: {}", e),
        }
    }

    fn handle_set_objective(&self, data: &mut Bytes) {
        match ClientboundSetObjectivePacket::deserialize(data) {
            Ok(pkt) => JavaSetObjectiveTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetObjective packet: {}", e),
        }
    }

    fn handle_set_score(&self, data: &mut Bytes) {
        match ClientboundSetScorePacket::deserialize(data) {
            Ok(pkt) => JavaSetScoreTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetScore packet: {}", e),
        }
    }

    fn handle_set_player_team(&self, data: &mut Bytes) {
        match ClientboundSetPlayerTeamPacket::deserialize(data) {
            Ok(pkt) => JavaSetPlayerTeamTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SetPlayerTeam packet: {}", e),
        }
    }

    fn handle_resource_pack_push(&self, data: &mut Bytes) {
        match ClientboundResourcePackPushPacket::deserialize(data) {
            Ok(pkt) => JavaResourcePackPushTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ResourcePackPush packet: {}", e),
        }
    }

    fn handle_select_advancements_tab(&self, data: &mut Bytes) {
        match ClientboundSelectAdvancementsTabPacket::deserialize(data) {
            Ok(pkt) => JavaSelectAdvancementsTabTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode SelectAdvancementsTab packet: {}", e),
        }
    }

    fn handle_block_changed_ack(&self, data: &mut Bytes) {
        match ClientboundBlockChangedAckPacket::deserialize(data) {
            Ok(pkt) => JavaBlockChangedAckTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode BlockChangedAck packet: {}", e),
        }
    }

    fn handle_award_stats(&self, data: &mut Bytes) {
        match ClientboundAwardStatsPacket::deserialize(data) {
            Ok(pkt) => JavaAwardStatsTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode AwardStats packet: {}", e),
        }
    }

    fn handle_commands(&self, data: &mut Bytes) {
        match ClientboundCommandsPacket::deserialize(data) {
            Ok(pkt) => JavaCommandsTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode Commands packet: {}", e),
        }
    }

    fn handle_container_set_data(&self, data: &mut Bytes) {
        match ClientboundContainerSetDataPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol packet to translator's expected format
                let translator_pkt = crate::translator::protocol::java::inventory::ClientboundContainerSetDataPacket {
                    container_id: pkt.container_id,
                    property: pkt.property,
                    value: pkt.value,
                };
                JavaContainerSetDataTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode ContainerSetData packet: {}", e),
        }
    }

    fn handle_open_book(&self, data: &mut Bytes) {
        match ClientboundOpenBookPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol packet to translator's expected format
                let hand = if pkt.hand == 0 {
                    crate::translator::protocol::java::inventory::Hand::MainHand
                } else {
                    crate::translator::protocol::java::inventory::Hand::OffHand
                };
                let translator_pkt = crate::translator::protocol::java::inventory::ClientboundOpenBookPacket { hand };
                JavaOpenBookTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode OpenBook packet: {}", e),
        }
    }

    fn handle_set_cursor_item(&self, data: &mut Bytes) {
        match ClientboundSetCursorItemPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol packet to translator's expected format
                // The protocol packet has ItemStackJava, translator expects Option<CursorItemStack>
                let contents = if pkt.item.item_id == 0 && pkt.item.count == 0 {
                    None // Empty item
                } else {
                    Some(crate::translator::protocol::java::inventory::CursorItemStack {
                        item_id: pkt.item.item_id,
                        count: pkt.item.count,
                        components: std::collections::HashMap::new(), // Component data not parsed yet
                    })
                };
                let translator_pkt = crate::translator::protocol::java::inventory::ClientboundSetCursorItemPacket { contents };
                JavaSetCursorItemTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode SetCursorItem packet: {}", e),
        }
    }

    fn handle_set_player_inventory(&self, data: &mut Bytes) {
        match ClientboundSetPlayerInventoryPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol packet to translator's expected format
                // The protocol packet has ItemStackJava, translator expects Option<InventoryItemStack>
                let contents = if pkt.item.item_id == 0 && pkt.item.count == 0 {
                    None // Empty item
                } else {
                    Some(crate::translator::protocol::java::inventory::InventoryItemStack {
                        item_id: pkt.item.item_id,
                        count: pkt.item.count,
                        components: std::collections::HashMap::new(), // Component data not parsed yet
                    })
                };
                let translator_pkt = crate::translator::protocol::java::inventory::ClientboundSetPlayerInventoryPacket {
                    slot: pkt.slot,
                    contents,
                };
                JavaSetPlayerInventoryTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode SetPlayerInventory packet: {}", e),
        }
    }

    fn handle_start_configuration(&self, data: &mut Bytes) {
        match ClientboundStartConfigurationPacket::deserialize(data) {
            Ok(_pkt) => {
                // Convert protocol packet to translator's expected format
                let translator_pkt = crate::translator::protocol::java::ClientboundStartConfigurationPacket;
                JavaStartConfigurationTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode StartConfiguration packet: {}", e),
        }
    }

    fn handle_mount_screen_open(&self, data: &mut Bytes) {
        match ClientboundMountScreenOpenPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol packet to translator's expected format
                let translator_pkt = crate::translator::protocol::java::inventory::ClientboundMountScreenOpenPacket {
                    container_id: pkt.container_id,
                    entity_id: pkt.entity_id,
                    slot_count: pkt.slot_count,
                };
                JavaMountScreenOpenTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode MountScreenOpen packet: {}", e),
        }
    }

    fn handle_merchant_offers(&self, data: &mut Bytes) {
        match ClientboundMerchantOffersPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol packet offers to translator's format
                let offers: Vec<crate::translator::protocol::java::inventory::VillagerTrade> = pkt
                    .offers
                    .into_iter()
                    .map(|offer| {
                        crate::translator::protocol::java::inventory::VillagerTrade {
                            item_cost_a: Some(crate::translator::protocol::java::inventory::VillagerItemCost {
                                item_id: offer.cost_a.item_id,
                                count: offer.cost_a.count,
                                components: std::collections::HashMap::new(),
                            }),
                            item_cost_b: offer.cost_b.map(|cost| {
                                crate::translator::protocol::java::inventory::VillagerItemCost {
                                    item_id: cost.item_id,
                                    count: cost.count,
                                    components: std::collections::HashMap::new(),
                                }
                            }),
                            result: crate::translator::protocol::java::inventory::TradeItemStack {
                                item_id: offer.result.item_id,
                                count: offer.result.count,
                                nbt: None,
                            },
                            uses: offer.uses,
                            max_uses: offer.max_uses,
                            xp: offer.xp,
                            price_multiplier: offer.price_multiplier,
                            special_price_diff: offer.special_price_diff,
                            demand: offer.demand,
                            out_of_stock: offer.out_of_stock,
                        }
                    })
                    .collect();

                let translator_pkt = crate::translator::protocol::java::inventory::ClientboundMerchantOffersPacket {
                    container_id: pkt.container_id,
                    offers,
                    villager_level: pkt.villager_level,
                    villager_xp: pkt.villager_xp,
                    show_progress: pkt.show_progress,
                    can_restock: pkt.can_restock,
                };
                JavaMerchantOffersTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode MerchantOffers packet: {}", e),
        }
    }

    fn handle_clear_dialog(&self, data: &mut Bytes) {
        match ClientboundClearDialogPacket::deserialize(data) {
            Ok(_pkt) => {
                let translator_pkt = crate::translator::protocol::java::clear_dialog::ClientboundClearDialogPacket;
                JavaClearDialogTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode ClearDialog packet: {}", e),
        }
    }

    fn handle_show_dialog_game(&self, data: &mut Bytes) {
        match ClientboundShowDialogGamePacket::deserialize(data) {
            Ok(pkt) => {
                let buttons: Vec<crate::translator::protocol::java::show_dialog_game::DialogButtonData> = pkt
                    .buttons
                    .into_iter()
                    .map(|b| crate::translator::protocol::java::show_dialog_game::DialogButtonData {
                        text: b.text,
                        id: b.id,
                    })
                    .collect();

                let dialog_data = crate::translator::protocol::java::show_dialog_game::DialogData {
                    dialog_type: pkt.dialog_type,
                    title: pkt.title,
                    body: pkt.body,
                    buttons,
                    can_close_with_escape: pkt.can_close_with_escape,
                };

                let translator_pkt = crate::translator::protocol::java::show_dialog_game::ClientboundShowDialogGamePacket {
                    dialog: dialog_data,
                };
                JavaShowDialogGameTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode ShowDialogGame packet: {}", e),
        }
    }

    // === Recipe and advancement packet handlers ===

    fn handle_recipe_book_add(&self, data: &mut Bytes) {
        use crate::translator::protocol::java::recipe_book_add::RecipeEntry;

        match ClientboundRecipeBookAddPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol entries to translator entries
                let entries: Vec<RecipeEntry> = pkt.entries.into_iter().map(|e| {
                    let display = convert_recipe_display(&self.session, &e.display);
                    RecipeEntry {
                        id: e.id,
                        category: e.category,
                        display,
                    }
                }).collect();

                let translator_pkt = crate::translator::protocol::java::recipe_book_add::ClientboundRecipeBookAddPacket {
                    replace: pkt.replace,
                    entries,
                };
                JavaRecipeBookAddTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode RecipeBookAdd packet: {}", e),
        }
    }

    fn handle_recipe_book_remove(&self, data: &mut Bytes) {
        match ClientboundRecipeBookRemovePacket::deserialize(data) {
            Ok(pkt) => {
                let translator_pkt = crate::translator::protocol::java::recipe_book_remove::ClientboundRecipeBookRemovePacket {
                    recipes: pkt.recipes,
                };
                JavaRecipeBookRemoveTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode RecipeBookRemove packet: {}", e),
        }
    }

    fn handle_update_advancements(&self, data: &mut Bytes) {
        use crate::translator::protocol::java::update_advancements::{
            JavaAdvancement, JavaAdvancementDisplayData, JavaAdvancementType,
        };
        use std::collections::HashMap;

        match ClientboundUpdateAdvancementsPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert protocol advancements to translator advancements
                let advancements: Vec<JavaAdvancement> = pkt.advancements.into_iter().map(|a| {
                    let display_data = a.display.map(|d| {
                        let advancement_type = match d.frame_type {
                            1 => JavaAdvancementType::Challenge,
                            2 => JavaAdvancementType::Goal,
                            _ => JavaAdvancementType::Task,
                        };
                        JavaAdvancementDisplayData {
                            title: d.title,
                            description: d.description,
                            hidden: (d.flags & 0x4) != 0,
                            show_toast: (d.flags & 0x2) != 0,
                            advancement_type,
                        }
                    });
                    JavaAdvancement {
                        id: a.id,
                        parent_id: a.parent,
                        display_data,
                        requirements: a.requirements,
                    }
                }).collect();

                // Convert progress
                let progress: HashMap<String, HashMap<String, i64>> = pkt.progress.into_iter().map(|(adv_id, criteria)| {
                    let criteria_map: HashMap<String, i64> = criteria.into_iter()
                        .filter_map(|c| c.achieved.map(|ts| (c.criterion, ts)))
                        .collect();
                    (adv_id, criteria_map)
                }).collect();

                let translator_pkt = crate::translator::protocol::java::update_advancements::ClientboundUpdateAdvancementsPacket {
                    reset: pkt.reset,
                    advancements,
                    removed_advancements: pkt.removed,
                    progress,
                };
                JavaUpdateAdvancementsTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode UpdateAdvancements packet: {}", e),
        }
    }

    fn handle_update_recipes(&self, data: &mut Bytes) {
        use crate::translator::protocol::java::update_recipes::{SelectableRecipe, RecipeInput};
        use std::collections::HashMap;

        match ClientboundUpdateRecipesPacket::deserialize(data) {
            Ok(pkt) => {
                // Convert item sets from Vec to HashMap
                let item_sets: HashMap<String, Vec<i32>> = pkt.item_sets.into_iter().collect();

                // Convert stonecutter recipes
                let stonecutter_recipes: Vec<SelectableRecipe> = pkt.stonecutter_recipes.into_iter()
                    .map(|r| {
                        let input = match r.input {
                            HolderSet::Direct(items) => RecipeInput::HolderSet { values: items },
                            HolderSet::Tag(tag) => RecipeInput::Tag { tag },
                        };
                        let recipe = convert_slot_display_to_recipe(&r.result);
                        SelectableRecipe { input, recipe }
                    })
                    .collect();

                let translator_pkt = crate::translator::protocol::java::update_recipes::ClientboundUpdateRecipesPacket {
                    item_sets,
                    stonecutter_recipes,
                };
                JavaUpdateRecipesTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => warn!("Failed to decode UpdateRecipes packet: {}", e),
        }
    }
}

/// Convert protocol recipe display to translator recipe display
fn convert_recipe_display(
    session: &crate::session::GeyserSession,
    display: &RecipeDisplayData,
) -> crate::translator::protocol::java::recipe_book_add::RecipeDisplay {
    use crate::translator::protocol::java::recipe_book_add::RecipeDisplay;

    match display {
        RecipeDisplayData::Shaped { width, height, ingredients, result, .. } => {
            let ing_vecs: Vec<Vec<i32>> = ingredients.iter()
                .map(|slot| extract_item_ids(session, slot))
                .collect();
            let (result_id, result_count) = extract_result(result);
            RecipeDisplay::CraftingShaped {
                width: *width,
                height: *height,
                ingredients: ing_vecs,
                result: result_id,
                result_count,
            }
        }
        RecipeDisplayData::Shapeless { ingredients, result, .. } => {
            let ing_vecs: Vec<Vec<i32>> = ingredients.iter()
                .map(|slot| extract_item_ids(session, slot))
                .collect();
            let (result_id, result_count) = extract_result(result);
            RecipeDisplay::CraftingShapeless {
                ingredients: ing_vecs,
                result: result_id,
                result_count,
            }
        }
        RecipeDisplayData::Furnace {
            ingredient, result, ..
        } => {
            let ingredient = extract_item_ids(session, ingredient);
            let (result, result_count) = extract_result(result);
            RecipeDisplay::Furnace {
                ingredient,
                result,
                result_count,
            }
        }
        RecipeDisplayData::Stonecutter { .. } => RecipeDisplay::Stonecutter,
        RecipeDisplayData::Smithing { template, base, addition, result, .. } => {
            // Skip these - Bedrock already knows about them from the TrimDataPacket. Matches
            // Java's `if (display.result() instanceof SmithingTrimDemoSlotDisplay) continue;`
            // in JavaRecipeBookAddTranslator.
            let is_trim = matches!(result, SlotDisplayData::SmithingTrim { .. });
            RecipeDisplay::Smithing {
                template: extract_item_ids(session, template),
                base: extract_item_ids(session, base),
                addition: extract_item_ids(session, addition),
                result: if is_trim { 0 } else { extract_item_ids(session, result).first().copied().unwrap_or(0) },
                is_trim,
            }
        }
    }
}

/// Extract item IDs from a slot display
fn extract_item_ids(session: &crate::session::GeyserSession, slot: &SlotDisplayData) -> Vec<i32> {
    match slot {
        SlotDisplayData::Empty => vec![],
        SlotDisplayData::AnyFuel => vec![],
        SlotDisplayData::Item(id) => vec![*id],
        SlotDisplayData::ItemStack { item_id, .. } => vec![*item_id],
        SlotDisplayData::Tag(tag) => {
            // Resolve the Java item tag to its concrete member item IDs, matching Java's
            // `session.getTagCache().getRaw(new Tag<>(JavaRegistries.ITEM, tag))`.
            let key = geyserite_protocol_java::data::ResourceKey::parse(tag);
            session
                .tag_cache()
                .get_raw(&crate::session::cache::tag_registry::item(), &key)
        }
        SlotDisplayData::SmithingTrim { .. } => vec![],
        SlotDisplayData::WithRemainder { input, .. } => extract_item_ids(session, input),
        SlotDisplayData::Composite(options) => {
            options.iter().flat_map(|o| extract_item_ids(session, o)).collect()
        }
        // New in protocol 775 (26.1) - not yet consumed by any recipe-book business logic.
        // Treated the same as the pre-existing opaque variants above (SmithingTrim) until a
        // later phase ports the recipe-book consumer for these: WithAnyPotion/Dyed wrap other
        // displays but don't resolve to a concrete list of item IDs the way Item/ItemStack/Tag
        // do, and OnlyWithComponent's `source` is itself just a filter predicate, not an item
        // list to surface here.
        SlotDisplayData::WithAnyPotion(_) => vec![],
        SlotDisplayData::OnlyWithComponent { .. } => vec![],
        SlotDisplayData::Dyed { .. } => vec![],
    }
}

/// Extract result item ID and count from a slot display
fn extract_result(slot: &SlotDisplayData) -> (i32, i32) {
    match slot {
        SlotDisplayData::Item(id) => (*id, 1),
        SlotDisplayData::ItemStack { item_id, count, .. } => (*item_id, *count),
        SlotDisplayData::Composite(options) => {
            options.first().map(|o| extract_result(o)).unwrap_or((0, 1))
        }
        _ => (0, 1),
    }
}

/// Convert protocol slot display to translator recipe slot display
fn convert_slot_display_to_recipe(slot: &SlotDisplayData) -> crate::translator::protocol::java::update_recipes::RecipeSlotDisplay {
    use crate::translator::protocol::java::update_recipes::RecipeSlotDisplay;

    match slot {
        SlotDisplayData::Empty => RecipeSlotDisplay::Empty,
        SlotDisplayData::Item(id) => RecipeSlotDisplay::Item { item_id: *id },
        SlotDisplayData::ItemStack { item_id, count, .. } => {
            RecipeSlotDisplay::ItemStack {
                item_id: *item_id,
                count: *count,
                components: std::collections::HashMap::new(),
            }
        }
        SlotDisplayData::Tag(tag) => RecipeSlotDisplay::Tag { tag: tag.clone() },
        SlotDisplayData::Composite(options) => {
            RecipeSlotDisplay::Composite {
                options: options.iter().map(|o| convert_slot_display_to_recipe(o)).collect()
            }
        }
        _ => RecipeSlotDisplay::Empty,
    }
}

#[cfg(test)]
mod dispatch_tests {
    use geyserite_protocol_java::packets::clientbound::{
        ClientboundLowDiskSpaceWarningPacket, ClientboundSetCameraPacket,
    };
    use geyserite_protocol_java::state::ProtocolState;
    use geyserite_protocol_java::MINECRAFT_CODEC;

    /// Regression test for the "ported but never wired" bug class documented in this
    /// project's CLAUDE.md: a translator can be fully implemented (see
    /// `translator/protocol/java/low_disk_space_warning.rs`) yet never actually reach
    /// its packet, because `JavaPacketHandler::handle_packet`'s `if`/`else if` chain is
    /// hand-written per packet type and dispatches by comparing the wire packet ID
    /// against `registry.get_clientbound_id::<P>()` for that exact type. If that
    /// `else if` branch is missing, the packet silently falls through to the trailing
    /// `else` ("Unhandled Java packet") and is dropped.
    ///
    /// A full end-to-end test that proves `handle_packet` routes a live
    /// `ClientboundLowDiskSpaceWarningPacket` all the way to
    /// `JavaLowDiskSpaceWarningTranslator::translate` (and out as a Bedrock
    /// `ToastRequestPacket`) would require a real `GeyserSession`, which requires a
    /// live `bedrock_protocol_rs::network::Connection` - that type's only constructor
    /// (`Connection::from_rak`) is `pub(crate)` to `bedrock-protocol-rs`, and
    /// `GeyserSession::new` (session/session.rs) is out of scope for this change. So
    /// instead this pins the one fact `handle_packet`'s new branch actually depends on
    /// at runtime: that `ClientboundLowDiskSpaceWarningPacket` is registered in the
    /// live GAME registry and resolves to a concrete, stable clientbound ID (50, per
    /// the `// ID 50: LowDiskSpaceWarning (NEW in 775)` comment in minecraft_codec.rs).
    /// `handle_packet`'s dispatch branch calls this exact same
    /// `registry.get_clientbound_id::<ClientboundLowDiskSpaceWarningPacket>()`
    /// expression (not a separately hand-maintained constant), so this test failing
    /// would mean the dispatch condition can never match any incoming packet either.
    #[test]
    fn low_disk_space_warning_is_registered_at_the_id_dispatch_depends_on() {
        let registry = MINECRAFT_CODEC
            .get_registry(ProtocolState::Game)
            .expect("GAME registry must exist");

        let id = registry.get_clientbound_id::<ClientboundLowDiskSpaceWarningPacket>();

        assert_eq!(
            id,
            Some(50),
            "ClientboundLowDiskSpaceWarningPacket must resolve to clientbound ID 50 - the \
             exact value `handle_packet`'s `else if Some(id) == \
             registry.get_clientbound_id::<ClientboundLowDiskSpaceWarningPacket>()` branch \
             compares against. If this changes or returns None, the dispatch branch added \
             for JavaLowDiskSpaceWarningTranslator can never be reached."
        );
    }

    /// Same regression coverage as
    /// `low_disk_space_warning_is_registered_at_the_id_dispatch_depends_on`, for the entity
    /// spectating feature's `JavaSetCameraTranslator` (`handle_set_camera`'s `else if Some(id)
    /// == registry.get_clientbound_id::<ClientboundSetCameraPacket>()` branch in
    /// `handle_packet`, added alongside `JavaSetCameraTranslator`). Pins the exact clientbound
    /// ID (93, per the `// ID 93: SetCamera` comment in minecraft_codec.rs, replacing the
    /// previous `skip_clientbound(1)` placeholder) that dispatch depends on resolving.
    #[test]
    fn set_camera_is_registered_at_the_id_dispatch_depends_on() {
        let registry = MINECRAFT_CODEC
            .get_registry(ProtocolState::Game)
            .expect("GAME registry must exist");

        let id = registry.get_clientbound_id::<ClientboundSetCameraPacket>();

        assert_eq!(
            id,
            Some(93),
            "ClientboundSetCameraPacket must resolve to clientbound ID 93 - the exact value \
             `handle_packet`'s `else if Some(id) == \
             registry.get_clientbound_id::<ClientboundSetCameraPacket>()` branch compares \
             against. If this changes or returns None, the dispatch branch added for \
             JavaSetCameraTranslator can never be reached."
        );
    }
}
