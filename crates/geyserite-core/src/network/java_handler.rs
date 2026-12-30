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

use std::sync::{Arc, LazyLock};

use bytes::Bytes;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::ClientboundTrackedWaypointPacket as JavaWireTrackedWaypointPacket;
use geyserite_protocol_java::packets::clientbound::WaypointData as JavaWireWaypointData;
use geyserite_protocol_java::packets::clientbound::WaypointOperation as JavaWireWaypointOperation;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::packets::ClientboundTabListPacket;
use geyserite_protocol_java::state::ProtocolState;
use geyserite_protocol_java::{JavaProtocolError, MINECRAFT_CODEC};

use super::downstream::DownstreamSession;
use super::java_packet::{self, JavaPacketError};
use super::unhandled_packets::{log_failure, log_unhandled_java};

use crate::origin::{self, JavaPositions};
use crate::session::cache::WaypointOperation;
use crate::session::geyser_session_adapter::{generic_reason, leave, DisconnectCause};
use crate::session::GeyserSession;
use crate::translator::protocol::java::inventory::{
    JavaContainerCloseTranslator, JavaContainerSetContentTranslator, JavaContainerSetDataTranslator,
    JavaContainerSetSlotTranslator, JavaMerchantOffersTranslator, JavaMountScreenOpenTranslator,
    JavaOpenBookTranslator, JavaOpenScreenTranslator, JavaSetCursorItemTranslator, JavaSetPlayerInventoryTranslator,
};
use crate::translator::protocol::java::scoreboard::{
    JavaResetScoreTranslator, JavaSetDisplayObjectiveTranslator, JavaSetObjectiveTranslator,
    JavaSetPlayerTeamTranslator, JavaSetScoreTranslator,
};
use crate::translator::protocol::java::{
    ClientboundTrackedWaypointPacket, JavaAddEntityMotionTranslator, JavaAddEntityTranslator, JavaAnimateTranslator,
    JavaAwardStatsTranslator, JavaBlockChangedAckTranslator, JavaBlockDestructionTranslator,
    JavaBlockEntityDataTranslator, JavaBlockEventTranslator, JavaBlockUpdateTranslator, JavaBossEventTranslator,
    JavaChangeDifficultyTranslator, JavaChunkBatchFinishedTranslator, JavaClearDialogTranslator,
    JavaClearTitlesTranslator, JavaCommandsTranslator, JavaCookieRequestTranslator, JavaCooldownTranslator,
    JavaCustomPayloadTranslator, JavaDamageEventTranslator, JavaDisconnectTranslator, JavaDisguisedChatTranslator,
    JavaEntityEventTranslator, JavaEntityPositionSyncTranslator, JavaExplodeTranslator, JavaForgetLevelChunkTranslator,
    JavaGameEventTranslator, JavaInitializeBorderTranslator, JavaKeepAliveTranslator,
    JavaLevelChunkWithLightTranslator, JavaLevelEventTranslator, JavaLevelParticlesTranslator, JavaLoginTranslator,
    JavaLowDiskSpaceWarningTranslator, JavaMapItemDataTranslator, JavaMoveEntityPosRotTranslator,
    JavaMoveEntityPosTranslator, JavaMoveEntityRotTranslator, JavaMoveMinecartTranslator, JavaMoveVehicleTranslator,
    JavaOpenSignEditorTranslator, JavaPingTranslator, JavaPlayerAbilitiesTranslator, JavaPlayerChatTranslator,
    JavaPlayerCombatKillTranslator, JavaPlayerInfoRemoveTranslator, JavaPlayerInfoUpdateTranslator,
    JavaPlayerLookAtTranslator, JavaPlayerPositionTranslator, JavaPlayerRotationTranslator,
    JavaRecipeBookAddTranslator, JavaRecipeBookRemoveTranslator, JavaRemoveEntitiesTranslator,
    JavaRemoveMobEffectTranslator, JavaResourcePackPushTranslator, JavaRespawnTranslator, JavaRotateHeadTranslator,
    JavaSectionBlocksUpdateTranslator, JavaSelectAdvancementsTabTranslator, JavaServerLinksTranslator,
    JavaSetActionBarTextTranslator, JavaSetBorderCenterTranslator, JavaSetBorderLerpSizeTranslator,
    JavaSetBorderSizeTranslator, JavaSetBorderWarningDelayTranslator, JavaSetBorderWarningDistanceTranslator,
    JavaSetCameraTranslator, JavaSetChunkCacheCenterTranslator, JavaSetChunkCacheRadiusTranslator,
    JavaSetDefaultSpawnPositionTranslator, JavaSetEntityDataTranslator, JavaSetEntityLinkTranslator,
    JavaSetEntityMotionTranslator, JavaSetEquipmentTranslator, JavaSetExperienceTranslator, JavaSetHealthTranslator,
    JavaSetHeldSlotTranslator, JavaSetPassengersTranslator, JavaSetSubtitleTextTranslator, JavaSetTimeTranslator,
    JavaSetTitleTextTranslator, JavaSetTitlesAnimationTranslator, JavaShowDialogGameTranslator,
    JavaSoundEntityTranslator, JavaSoundTranslator, JavaStartConfigurationTranslator, JavaStopSoundTranslator,
    JavaStoreCookieTranslator, JavaSwingAnimationTranslator, JavaSystemChatTranslator, JavaTakeItemEntityTranslator,
    JavaTeleportEntityTranslator, JavaTickingStateTranslator, JavaTickingStepTranslator, JavaTrackedWaypointTranslator,
    JavaTransferPacketTranslator, JavaUpdateAdvancementsTranslator, JavaUpdateAttributesTranslator,
    JavaUpdateMobEffectTranslator, JavaUpdateRecipesTranslator, JavaUpdateTagsTranslator, WaypointData, WaypointIcon,
    WaypointIdentity, WaypointPayload,
};
use crate::translator::PacketTranslator;

type Handler = fn(&JavaPacketHandler, &mut Bytes);

/// What to do with a packet, by its id.
///
/// Ported from: `Registries.JAVA_PACKET_TRANSLATORS`
static HANDLERS: LazyLock<Vec<Option<Handler>>> = LazyLock::new(|| {
    let mut handlers = Vec::new();
    add::<ClientboundAddEntityPacket>(&mut handlers, JavaPacketHandler::handle_add_entity);
    add::<ClientboundAddEntityMotionPacket>(&mut handlers, JavaPacketHandler::handle_add_entity_motion);
    add::<ClientboundAnimatePacket>(&mut handlers, JavaPacketHandler::handle_animate);
    add::<ClientboundSwingAnimationPacket>(&mut handlers, JavaPacketHandler::handle_swing_animation);
    add::<ClientboundAwardStatsPacket>(&mut handlers, JavaPacketHandler::handle_award_stats);
    add::<ClientboundBlockChangedAckPacket>(&mut handlers, JavaPacketHandler::handle_block_changed_ack);
    add::<ClientboundBlockDestructionPacket>(&mut handlers, JavaPacketHandler::handle_block_destruction);
    add::<ClientboundKeepAlivePacket>(&mut handlers, JavaPacketHandler::handle_keep_alive);
    add::<ClientboundLoginPacket>(&mut handlers, JavaPacketHandler::handle_login);
    add::<ClientboundMapItemDataPacket>(&mut handlers, JavaPacketHandler::handle_map_item_data);
    add::<ClientboundPingPacket>(&mut handlers, JavaPacketHandler::handle_ping);
    add::<ClientboundChangeDifficultyPacket>(&mut handlers, JavaPacketHandler::handle_change_difficulty);
    add::<ClientboundChunkBatchFinishedPacket>(&mut handlers, JavaPacketHandler::handle_chunk_batch_finished);
    add::<ClientboundSystemChatPacket>(&mut handlers, JavaPacketHandler::handle_system_chat);
    add::<ClientboundDisconnectPacket>(&mut handlers, JavaPacketHandler::handle_disconnect);
    add::<ClientboundExplodePacket>(&mut handlers, JavaPacketHandler::handle_explode);
    add::<ClientboundForgetLevelChunkPacket>(&mut handlers, JavaPacketHandler::handle_forget_level_chunk);
    add::<ClientboundLevelChunkWithLightPacket>(&mut handlers, JavaPacketHandler::handle_level_chunk_with_light);
    add::<ClientboundGameEventPacket>(&mut handlers, JavaPacketHandler::handle_game_event);
    add::<ClientboundTickingStatePacket>(&mut handlers, JavaPacketHandler::handle_ticking_state);
    add::<ClientboundTickingStepPacket>(&mut handlers, JavaPacketHandler::handle_ticking_step);
    add::<ClientboundSetTimePacket>(&mut handlers, JavaPacketHandler::handle_set_time);
    add::<ClientboundRespawnPacket>(&mut handlers, JavaPacketHandler::handle_respawn);
    add::<ClientboundPlayerAbilitiesPacket>(&mut handlers, JavaPacketHandler::handle_player_abilities);
    add::<ClientboundPlayerChatPacket>(&mut handlers, JavaPacketHandler::handle_player_chat);
    add::<ClientboundPlayerPositionPacket>(&mut handlers, JavaPacketHandler::handle_player_position);
    add::<ClientboundPlayerRotationPacket>(&mut handlers, JavaPacketHandler::handle_player_rotation);
    add::<ClientboundRecipeBookAddPacket>(&mut handlers, JavaPacketHandler::handle_recipe_book_add);
    add::<ClientboundRecipeBookRemovePacket>(&mut handlers, JavaPacketHandler::handle_recipe_book_remove);
    add::<ClientboundMoveEntityPosPacket>(&mut handlers, JavaPacketHandler::handle_move_entity_pos);
    add::<ClientboundMoveEntityPosRotPacket>(&mut handlers, JavaPacketHandler::handle_move_entity_pos_rot);
    add::<ClientboundMoveMinecartPacket>(&mut handlers, JavaPacketHandler::handle_move_minecart);
    add::<ClientboundMoveEntityRotPacket>(&mut handlers, JavaPacketHandler::handle_move_entity_rot);
    add::<ClientboundMoveVehiclePacket>(&mut handlers, JavaPacketHandler::handle_move_vehicle);
    add::<ClientboundSetEntityMotionPacket>(&mut handlers, JavaPacketHandler::handle_set_entity_motion);
    add::<ClientboundSetExperiencePacket>(&mut handlers, JavaPacketHandler::handle_set_experience);
    add::<ClientboundSetHealthPacket>(&mut handlers, JavaPacketHandler::handle_set_health);
    add::<ClientboundSetHeldSlotPacket>(&mut handlers, JavaPacketHandler::handle_set_held_slot);
    add::<ClientboundRemoveEntitiesPacket>(&mut handlers, JavaPacketHandler::handle_remove_entities);
    add::<ClientboundRemoveMobEffectPacket>(&mut handlers, JavaPacketHandler::handle_remove_mob_effect);
    add::<ClientboundUpdateMobEffectPacket>(&mut handlers, JavaPacketHandler::handle_update_mob_effect);
    add::<ClientboundUpdateRecipesPacket>(&mut handlers, JavaPacketHandler::handle_update_recipes);
    add::<ClientboundSetTitleTextPacket>(&mut handlers, JavaPacketHandler::handle_set_title_text);
    add::<ClientboundSetSubtitleTextPacket>(&mut handlers, JavaPacketHandler::handle_set_subtitle_text);
    add::<ClientboundSetActionBarTextPacket>(&mut handlers, JavaPacketHandler::handle_set_action_bar_text);
    add::<ClientboundSetCameraPacket>(&mut handlers, JavaPacketHandler::handle_set_camera);
    add::<ClientboundSetChunkCacheCenterPacket>(&mut handlers, JavaPacketHandler::handle_set_chunk_cache_center);
    add::<ClientboundSetChunkCacheRadiusPacket>(&mut handlers, JavaPacketHandler::handle_set_chunk_cache_radius);
    add::<ClientboundSetDefaultSpawnPositionPacket>(
        &mut handlers,
        JavaPacketHandler::handle_set_default_spawn_position,
    );
    add::<ClientboundSetTitlesAnimationPacket>(&mut handlers, JavaPacketHandler::handle_set_titles_animation);
    add::<ClientboundClearTitlesPacket>(&mut handlers, JavaPacketHandler::handle_clear_titles);
    add::<ClientboundPlayerInfoUpdatePacket>(&mut handlers, JavaPacketHandler::handle_player_info_update);
    add::<ClientboundPlayerInfoRemovePacket>(&mut handlers, JavaPacketHandler::handle_player_info_remove);
    add::<ClientboundRotateHeadPacket>(&mut handlers, JavaPacketHandler::handle_rotate_head);
    add::<ClientboundDisguisedChatPacket>(&mut handlers, JavaPacketHandler::handle_disguised_chat);
    add::<ClientboundEntityEventPacket>(&mut handlers, JavaPacketHandler::handle_entity_event);
    add::<ClientboundDamageEventPacket>(&mut handlers, JavaPacketHandler::handle_damage_event);
    add::<ClientboundPlayerCombatKillPacket>(&mut handlers, JavaPacketHandler::handle_player_combat_kill);
    add::<ClientboundInitializeBorderPacket>(&mut handlers, JavaPacketHandler::handle_initialize_border);
    add::<ClientboundSetBorderCenterPacket>(&mut handlers, JavaPacketHandler::handle_set_border_center);
    add::<ClientboundSetBorderLerpSizePacket>(&mut handlers, JavaPacketHandler::handle_set_border_lerp_size);
    add::<ClientboundSetBorderSizePacket>(&mut handlers, JavaPacketHandler::handle_set_border_size);
    add::<ClientboundSetBorderWarningDelayPacket>(&mut handlers, JavaPacketHandler::handle_set_border_warning_delay);
    add::<ClientboundSetBorderWarningDistancePacket>(
        &mut handlers,
        JavaPacketHandler::handle_set_border_warning_distance,
    );
    add::<ClientboundUpdateTagsPacket>(&mut handlers, JavaPacketHandler::handle_update_tags);
    add::<ClientboundSoundEntityPacket>(&mut handlers, JavaPacketHandler::handle_sound_entity);
    add::<ClientboundSoundPacket>(&mut handlers, JavaPacketHandler::handle_sound);
    add::<ClientboundStopSoundPacket>(&mut handlers, JavaPacketHandler::handle_stop_sound);
    add::<ClientboundPlayerLookAtPacket>(&mut handlers, JavaPacketHandler::handle_player_look_at);
    add::<ClientboundSetEntityLinkPacket>(&mut handlers, JavaPacketHandler::handle_set_entity_link);
    add::<ClientboundTeleportEntityPacket>(&mut handlers, JavaPacketHandler::handle_teleport_entity);
    add::<ClientboundTransferPacket>(&mut handlers, JavaPacketHandler::handle_transfer);
    add::<ClientboundUpdateAdvancementsPacket>(&mut handlers, JavaPacketHandler::handle_update_advancements);
    add::<ClientboundBlockUpdatePacket>(&mut handlers, JavaPacketHandler::handle_block_update);
    add::<ClientboundBlockEntityDataPacket>(&mut handlers, JavaPacketHandler::handle_block_entity_data);
    add::<ClientboundBlockEventPacket>(&mut handlers, JavaPacketHandler::handle_block_event);
    add::<ClientboundBossEventPacket>(&mut handlers, JavaPacketHandler::handle_boss_event);
    add::<ClientboundLevelEventPacket>(&mut handlers, JavaPacketHandler::handle_level_event);
    add::<ClientboundLevelParticlesPacket>(&mut handlers, JavaPacketHandler::handle_level_particles);
    add::<ClientboundEntityPositionSyncPacket>(&mut handlers, JavaPacketHandler::handle_entity_position_sync);
    add::<ClientboundSectionBlocksUpdatePacket>(&mut handlers, JavaPacketHandler::handle_section_blocks_update);
    add::<ClientboundSetEntityDataPacket>(&mut handlers, JavaPacketHandler::handle_set_entity_data);
    add::<ClientboundSetEquipmentPacket>(&mut handlers, JavaPacketHandler::handle_set_equipment);
    add::<ClientboundSetPassengersPacket>(&mut handlers, JavaPacketHandler::handle_set_passengers);
    add::<ClientboundTakeItemEntityPacket>(&mut handlers, JavaPacketHandler::handle_take_item_entity);
    add::<ClientboundContainerClosePacket>(&mut handlers, JavaPacketHandler::handle_container_close);
    add::<ClientboundContainerSetContentPacket>(&mut handlers, JavaPacketHandler::handle_container_set_content);
    add::<ClientboundContainerSetSlotPacket>(&mut handlers, JavaPacketHandler::handle_container_set_slot);
    add::<ClientboundCooldownPacket>(&mut handlers, JavaPacketHandler::handle_cooldown);
    add::<ClientboundCustomPayloadPacket>(&mut handlers, JavaPacketHandler::handle_custom_payload);
    add::<ClientboundOpenScreenPacket>(&mut handlers, JavaPacketHandler::handle_open_screen);
    add::<ClientboundOpenSignEditorPacket>(&mut handlers, JavaPacketHandler::handle_open_sign_editor);
    add::<ClientboundUpdateAttributesPacket>(&mut handlers, JavaPacketHandler::handle_update_attributes);
    add::<ClientboundResetScorePacket>(&mut handlers, JavaPacketHandler::handle_reset_score);
    add::<ClientboundSetDisplayObjectivePacket>(&mut handlers, JavaPacketHandler::handle_set_display_objective);
    add::<ClientboundSetObjectivePacket>(&mut handlers, JavaPacketHandler::handle_set_objective);
    add::<ClientboundSetScorePacket>(&mut handlers, JavaPacketHandler::handle_set_score);
    add::<ClientboundSetPlayerTeamPacket>(&mut handlers, JavaPacketHandler::handle_set_player_team);
    add::<ClientboundResourcePackPushPacket>(&mut handlers, JavaPacketHandler::handle_resource_pack_push);
    add::<ClientboundSelectAdvancementsTabPacket>(&mut handlers, JavaPacketHandler::handle_select_advancements_tab);
    add::<ClientboundCommandsPacket>(&mut handlers, JavaPacketHandler::handle_commands);
    add::<ClientboundContainerSetDataPacket>(&mut handlers, JavaPacketHandler::handle_container_set_data);
    add::<ClientboundOpenBookPacket>(&mut handlers, JavaPacketHandler::handle_open_book);
    add::<ClientboundSetCursorItemPacket>(&mut handlers, JavaPacketHandler::handle_set_cursor_item);
    add::<ClientboundSetPlayerInventoryPacket>(&mut handlers, JavaPacketHandler::handle_set_player_inventory);
    add::<ClientboundStartConfigurationPacket>(&mut handlers, JavaPacketHandler::handle_start_configuration);
    add::<ClientboundMountScreenOpenPacket>(&mut handlers, JavaPacketHandler::handle_mount_screen_open);
    add::<ClientboundMerchantOffersPacket>(&mut handlers, JavaPacketHandler::handle_merchant_offers);
    add::<ClientboundClearDialogPacket>(&mut handlers, JavaPacketHandler::handle_clear_dialog);
    add::<ClientboundShowDialogGamePacket>(&mut handlers, JavaPacketHandler::handle_show_dialog_game);
    add::<ClientboundServerLinksPacket>(&mut handlers, JavaPacketHandler::handle_server_links);
    add::<ClientboundTabListPacket>(&mut handlers, JavaPacketHandler::handle_tab_list);
    add::<ClientboundCookieRequestPacket>(&mut handlers, JavaPacketHandler::handle_cookie_request);
    add::<ClientboundStoreCookiePacket>(&mut handlers, JavaPacketHandler::handle_store_cookie);
    add::<JavaWireTrackedWaypointPacket>(&mut handlers, JavaPacketHandler::handle_tracked_waypoint);
    add::<ClientboundLowDiskSpaceWarningPacket>(&mut handlers, JavaPacketHandler::handle_low_disk_space_warning);
    add::<ClientboundGameRuleValuesPacket>(&mut handlers, JavaPacketHandler::handle_game_rule_values);
    handlers
});

/// # Panics
/// If the codec doesn't know the packet, or if it has a handler already
fn add<P: 'static>(handlers: &mut Vec<Option<Handler>>, handler: Handler) {
    let name = std::any::type_name::<P>();
    let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game);
    let id = registry.and_then(geyserite_protocol_java::PacketRegistry::get_clientbound_id::<P>);
    let id = id.unwrap_or_else(|| panic!("{name} has no id")) as usize;
    if handlers.len() <= id {
        handlers.resize(id + 1, None);
    }
    assert!(handlers[id].replace(handler).is_none(), "{name} has two handlers");
}

/// Handles packets from the Java server
///
/// Based on Java's various Java packet handlers.
/// Decodes raw packets and dispatches them to translators.
pub struct JavaPacketHandler {
    /// The session this handler is for
    session: Arc<GeyserSession>,
    /// The connection from which the packets come, if there is one
    downstream: Option<DownstreamSession>,
}

impl JavaPacketHandler {
    /// Create a new Java packet handler for a session
    pub fn new(session: Arc<GeyserSession>) -> Self {
        let downstream = session.downstream().read().clone();
        Self { session, downstream }
    }

    /// Ends the connection because of a packet that nobody can read
    pub(crate) fn fail(&self, error: &JavaProtocolError) {
        self.session.erosion().reset();
        if let Some(downstream) = &self.downstream {
            leave(&self.session, downstream, &generic_reason(error), Some(DisconnectCause::Other(error.to_string())));
        }
    }

    pub fn session(&self) -> &GeyserSession {
        &self.session
    }

    /// Handle a received raw packet from the Java server
    ///
    pub fn handle_packet(&self, packet: RawPacket) {
        // Taken and not borrowed: the first copy of `Bytes` allocates
        let RawPacket { id, mut data, .. } = packet;

        tracing::trace!("[JAVA RECV] PacketID={id} (0x{id:02X}) DataLen={}", data.len());

        // Capture packet if recording enabled
        #[cfg(feature = "packet-capture")]
        let is_new = !crate::session::event_loop::is_second_turn();
        #[cfg(feature = "packet-capture")]
        if let Some(recorder) = self.session.packet_recorder().filter(|_| is_new) {
            let packet_name = format!("JavaPacket_{id:#x}");
            recorder.record_java_ingress(
                id as u32,
                &packet_name,
                "Game", // Java packets in this handler are all Game state
                &data,
            );
        }

        match usize::try_from(id).ok().and_then(|id| HANDLERS.get(id).copied().flatten()) {
            Some(handle) => handle(self, &mut data),
            None => log_unhandled_java(ProtocolState::Game, id),
        }
    }

    /// Every position in the packet is where the client has it, see [`crate::origin`]
    #[inline]
    fn read<P: geyserite_protocol_java::MinecraftPacket + JavaPositions>(
        &self,
        data: &mut Bytes,
    ) -> Result<P, JavaPacketError> {
        origin::read(&self.session, data)
    }

    // === Packet handlers ===

    fn handle_add_entity(&self, data: &mut Bytes) {
        tracing::debug!("[JAVA HANDLER] handle_add_entity called with {} bytes", data.len());
        match self.read::<ClientboundAddEntityPacket>(data) {
            Ok(pkt) => {
                tracing::debug!(
                    "[JAVA HANDLER] AddEntity deserialized: entity_id={}, type={}",
                    pkt.entity_id,
                    pkt.entity_type
                );
                JavaAddEntityTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "AddEntity", &e),
        }
    }

    fn handle_keep_alive(&self, data: &mut Bytes) {
        match self.read::<ClientboundKeepAlivePacket>(data) {
            Ok(pkt) => JavaKeepAliveTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "KeepAlive", &e),
        }
    }

    fn handle_login(&self, data: &mut Bytes) {
        match self.read::<ClientboundLoginPacket>(data) {
            Ok(pkt) => {
                self.session.telemetry().joined_server();
                JavaLoginTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "Login", &e),
        }
    }

    fn handle_map_item_data(&self, data: &mut Bytes) {
        match self.read::<ClientboundMapItemDataPacket>(data) {
            Ok(pkt) => JavaMapItemDataTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "MapItemData", &e),
        }
    }

    fn handle_ping(&self, data: &mut Bytes) {
        match self.read::<ClientboundPingPacket>(data) {
            Ok(pkt) => JavaPingTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Ping", &e),
        }
    }

    fn handle_change_difficulty(&self, data: &mut Bytes) {
        match self.read::<ClientboundChangeDifficultyPacket>(data) {
            Ok(pkt) => JavaChangeDifficultyTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ChangeDifficulty", &e),
        }
    }

    fn handle_system_chat(&self, data: &mut Bytes) {
        match self.read::<ClientboundSystemChatPacket>(data) {
            Ok(pkt) => JavaSystemChatTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SystemChat", &e),
        }
    }

    fn handle_disconnect(&self, data: &mut Bytes) {
        match self.read::<ClientboundDisconnectPacket>(data) {
            Ok(pkt) => JavaDisconnectTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Disconnect", &e),
        }
    }

    fn handle_game_event(&self, data: &mut Bytes) {
        match self.read::<ClientboundGameEventPacket>(data) {
            Ok(pkt) => JavaGameEventTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "GameEvent", &e),
        }
    }

    fn handle_ticking_state(&self, data: &mut Bytes) {
        match self.read::<ClientboundTickingStatePacket>(data) {
            Ok(pkt) => JavaTickingStateTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "TickingState", &e),
        }
    }

    fn handle_ticking_step(&self, data: &mut Bytes) {
        match self.read::<ClientboundTickingStepPacket>(data) {
            Ok(pkt) => JavaTickingStepTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "TickingStep", &e),
        }
    }

    fn handle_set_time(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetTimePacket>(data) {
            Ok(pkt) => JavaSetTimeTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetTime", &e),
        }
    }

    fn handle_respawn(&self, data: &mut Bytes) {
        match self.read::<ClientboundRespawnPacket>(data) {
            Ok(pkt) => JavaRespawnTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Respawn", &e),
        }
    }

    fn handle_player_abilities(&self, data: &mut Bytes) {
        match self.read::<ClientboundPlayerAbilitiesPacket>(data) {
            Ok(pkt) => JavaPlayerAbilitiesTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "PlayerAbilities", &e),
        }
    }

    fn handle_player_chat(&self, data: &mut Bytes) {
        match self.read::<ClientboundPlayerChatPacket>(data) {
            Ok(pkt) => JavaPlayerChatTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "PlayerChat", &e),
        }
    }

    fn handle_player_position(&self, data: &mut Bytes) {
        // The offset may have to move before the position in it can
        match java_packet::read::<ClientboundPlayerPositionPacket>(data) {
            Ok(pkt) => {
                let entity = self.session.player_entity();
                let cur = entity.position();
                tracing::debug!(
                    "[JAVA-POSITION] id={} raw=({:.2}, {:.2}, {:.2}) flags=0x{:X} player=({:.2}, {:.2}, {:.2}) delta=({:.6}, {:.6}, {:.6})",
                    pkt.id, pkt.position.x, pkt.position.y, pkt.position.z,
                    pkt.relatives.flags,
                    cur.x, cur.y, cur.z,
                    pkt.delta_movement.x, pkt.delta_movement.y, pkt.delta_movement.z
                );
                origin::teleport(&self.session, pkt, |pkt| JavaPlayerPositionTranslator.translate(&self.session, pkt));
            }
            Err(e) => log_failure(&self.session, "PlayerPosition", &e),
        }
    }

    fn handle_player_rotation(&self, data: &mut Bytes) {
        match self.read::<ClientboundPlayerRotationPacket>(data) {
            Ok(pkt) => JavaPlayerRotationTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "PlayerRotation", &e),
        }
    }

    fn handle_move_entity_pos(&self, data: &mut Bytes) {
        match self.read::<ClientboundMoveEntityPosPacket>(data) {
            Ok(pkt) => JavaMoveEntityPosTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "MoveEntityPos", &e),
        }
    }

    fn handle_move_entity_pos_rot(&self, data: &mut Bytes) {
        match self.read::<ClientboundMoveEntityPosRotPacket>(data) {
            Ok(pkt) => JavaMoveEntityPosRotTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "MoveEntityPosRot", &e),
        }
    }

    fn handle_move_minecart(&self, data: &mut Bytes) {
        match self.read::<ClientboundMoveMinecartPacket>(data) {
            Ok(pkt) => JavaMoveMinecartTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "MoveMinecart", &e),
        }
    }

    fn handle_move_entity_rot(&self, data: &mut Bytes) {
        match self.read::<ClientboundMoveEntityRotPacket>(data) {
            Ok(pkt) => JavaMoveEntityRotTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "MoveEntityRot", &e),
        }
    }

    fn handle_move_vehicle(&self, data: &mut Bytes) {
        match self.read::<ClientboundMoveVehiclePacket>(data) {
            Ok(pkt) => JavaMoveVehicleTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "MoveVehicle", &e),
        }
    }

    fn handle_add_entity_motion(&self, data: &mut Bytes) {
        match self.read::<ClientboundAddEntityMotionPacket>(data) {
            Ok(pkt) => JavaAddEntityMotionTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "AddEntityMotion", &e),
        }
    }

    fn handle_set_entity_motion(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetEntityMotionPacket>(data) {
            Ok(pkt) => JavaSetEntityMotionTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetEntityMotion", &e),
        }
    }

    fn handle_set_experience(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetExperiencePacket>(data) {
            Ok(pkt) => JavaSetExperienceTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetExperience", &e),
        }
    }

    fn handle_set_health(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetHealthPacket>(data) {
            Ok(pkt) => JavaSetHealthTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetHealth", &e),
        }
    }

    fn handle_set_held_slot(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetHeldSlotPacket>(data) {
            Ok(pkt) => JavaSetHeldSlotTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetHeldSlot", &e),
        }
    }

    fn handle_remove_entities(&self, data: &mut Bytes) {
        match self.read::<ClientboundRemoveEntitiesPacket>(data) {
            Ok(pkt) => JavaRemoveEntitiesTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "RemoveEntities", &e),
        }
    }

    fn handle_remove_mob_effect(&self, data: &mut Bytes) {
        match self.read::<ClientboundRemoveMobEffectPacket>(data) {
            Ok(pkt) => JavaRemoveMobEffectTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "RemoveMobEffect", &e),
        }
    }

    fn handle_update_mob_effect(&self, data: &mut Bytes) {
        match self.read::<ClientboundUpdateMobEffectPacket>(data) {
            Ok(pkt) => JavaUpdateMobEffectTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "UpdateMobEffect", &e),
        }
    }

    fn handle_set_title_text(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetTitleTextPacket>(data) {
            Ok(pkt) => JavaSetTitleTextTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetTitleText", &e),
        }
    }

    fn handle_set_subtitle_text(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetSubtitleTextPacket>(data) {
            Ok(pkt) => JavaSetSubtitleTextTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetSubtitleText", &e),
        }
    }

    fn handle_set_action_bar_text(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetActionBarTextPacket>(data) {
            Ok(pkt) => JavaSetActionBarTextTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetActionBarText", &e),
        }
    }

    fn handle_set_titles_animation(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetTitlesAnimationPacket>(data) {
            Ok(pkt) => JavaSetTitlesAnimationTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetTitlesAnimation", &e),
        }
    }

    fn handle_clear_titles(&self, data: &mut Bytes) {
        match self.read::<ClientboundClearTitlesPacket>(data) {
            Ok(pkt) => JavaClearTitlesTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ClearTitles", &e),
        }
    }

    // === Chunk-related packet handlers ===

    fn handle_chunk_batch_finished(&self, data: &mut Bytes) {
        match self.read::<ClientboundChunkBatchFinishedPacket>(data) {
            Ok(pkt) => {
                tracing::debug!("[CHUNK BATCH] Batch finished, size={}", pkt.batch_size);
                JavaChunkBatchFinishedTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "ChunkBatchFinished", &e),
        }
    }

    fn handle_explode(&self, data: &mut Bytes) {
        match self.read::<ClientboundExplodePacket>(data) {
            Ok(pkt) => JavaExplodeTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Explode", &e),
        }
    }

    fn handle_forget_level_chunk(&self, data: &mut Bytes) {
        match self.read::<ClientboundForgetLevelChunkPacket>(data) {
            Ok(pkt) => JavaForgetLevelChunkTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ForgetLevelChunk", &e),
        }
    }

    fn handle_level_chunk_with_light(&self, data: &mut Bytes) {
        match self.read::<ClientboundLevelChunkWithLightPacket>(data) {
            Ok(pkt) => JavaLevelChunkWithLightTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "LevelChunkWithLight", &e),
        }
    }

    fn handle_set_camera(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetCameraPacket>(data) {
            Ok(pkt) => JavaSetCameraTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetCamera", &e),
        }
    }

    fn handle_set_chunk_cache_center(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetChunkCacheCenterPacket>(data) {
            Ok(pkt) => JavaSetChunkCacheCenterTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetChunkCacheCenter", &e),
        }
    }

    fn handle_set_chunk_cache_radius(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetChunkCacheRadiusPacket>(data) {
            Ok(pkt) => JavaSetChunkCacheRadiusTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetChunkCacheRadius", &e),
        }
    }

    fn handle_set_default_spawn_position(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetDefaultSpawnPositionPacket>(data) {
            Ok(pkt) => JavaSetDefaultSpawnPositionTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetDefaultSpawnPosition", &e),
        }
    }

    // === Player info packet handlers ===

    fn handle_player_info_update(&self, data: &mut Bytes) {
        match self.read::<ClientboundPlayerInfoUpdatePacket>(data) {
            Ok(pkt) => JavaPlayerInfoUpdateTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "PlayerInfoUpdate", &e),
        }
    }

    fn handle_player_info_remove(&self, data: &mut Bytes) {
        match self.read::<ClientboundPlayerInfoRemovePacket>(data) {
            Ok(pkt) => JavaPlayerInfoRemoveTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "PlayerInfoRemove", &e),
        }
    }

    // === Entity event packet handlers ===

    fn handle_rotate_head(&self, data: &mut Bytes) {
        match self.read::<ClientboundRotateHeadPacket>(data) {
            Ok(pkt) => JavaRotateHeadTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "RotateHead", &e),
        }
    }

    fn handle_disguised_chat(&self, data: &mut Bytes) {
        match self.read::<ClientboundDisguisedChatPacket>(data) {
            Ok(pkt) => JavaDisguisedChatTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "DisguisedChat", &e),
        }
    }

    fn handle_entity_event(&self, data: &mut Bytes) {
        match self.read::<ClientboundEntityEventPacket>(data) {
            Ok(pkt) => JavaEntityEventTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "EntityEvent", &e),
        }
    }

    fn handle_animate(&self, data: &mut Bytes) {
        match self.read::<ClientboundAnimatePacket>(data) {
            Ok(pkt) => JavaAnimateTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Animate", &e),
        }
    }

    fn handle_swing_animation(&self, data: &mut Bytes) {
        match self.read::<ClientboundSwingAnimationPacket>(data) {
            Ok(pkt) => JavaSwingAnimationTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SwingAnimation", &e),
        }
    }

    fn handle_block_destruction(&self, data: &mut Bytes) {
        match self.read::<ClientboundBlockDestructionPacket>(data) {
            Ok(pkt) => JavaBlockDestructionTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "BlockDestruction", &e),
        }
    }

    fn handle_damage_event(&self, data: &mut Bytes) {
        match self.read::<ClientboundDamageEventPacket>(data) {
            Ok(pkt) => JavaDamageEventTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "DamageEvent", &e),
        }
    }

    fn handle_player_combat_kill(&self, data: &mut Bytes) {
        match self.read::<ClientboundPlayerCombatKillPacket>(data) {
            Ok(pkt) => JavaPlayerCombatKillTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "PlayerCombatKill", &e),
        }
    }

    // === World border packet handlers ===

    fn handle_initialize_border(&self, data: &mut Bytes) {
        match self.read::<ClientboundInitializeBorderPacket>(data) {
            Ok(pkt) => JavaInitializeBorderTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "InitializeBorder", &e),
        }
    }

    fn handle_set_border_center(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetBorderCenterPacket>(data) {
            Ok(pkt) => JavaSetBorderCenterTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetBorderCenter", &e),
        }
    }

    fn handle_set_border_lerp_size(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetBorderLerpSizePacket>(data) {
            Ok(pkt) => JavaSetBorderLerpSizeTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetBorderLerpSize", &e),
        }
    }

    fn handle_set_border_size(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetBorderSizePacket>(data) {
            Ok(pkt) => JavaSetBorderSizeTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetBorderSize", &e),
        }
    }

    fn handle_set_border_warning_delay(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetBorderWarningDelayPacket>(data) {
            Ok(pkt) => JavaSetBorderWarningDelayTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetBorderWarningDelay", &e),
        }
    }

    fn handle_set_border_warning_distance(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetBorderWarningDistancePacket>(data) {
            Ok(pkt) => JavaSetBorderWarningDistanceTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetBorderWarningDistance", &e),
        }
    }

    // === Tag packet handlers ===

    fn handle_update_tags(&self, data: &mut Bytes) {
        match self.read::<ClientboundUpdateTagsPacket>(data) {
            Ok(pkt) => JavaUpdateTagsTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "UpdateTags", &e),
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
        match self.read::<JavaWireTrackedWaypointPacket>(data) {
            Ok(pkt) => {
                let identity = match pkt.uuid {
                    Some(uuid) => WaypointIdentity::Uuid(uuid),
                    None => WaypointIdentity::Id(pkt.id.unwrap_or_default()),
                };

                let payload = match pkt.data {
                    JavaWireWaypointData::Empty => None,
                    JavaWireWaypointData::Vec3i { x, y, z } => Some(WaypointPayload::Vec3i { x, y, z }),
                    JavaWireWaypointData::Chunk { chunk_x, chunk_z } => {
                        Some(WaypointPayload::Chunk { chunk_x, chunk_z })
                    }
                    JavaWireWaypointData::Azimuth { angle } => Some(WaypointPayload::Azimuth { angle }),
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
                        icon: WaypointIcon { style: pkt.icon.style, color: pkt.icon.color },
                        payload,
                    },
                };

                JavaTrackedWaypointTranslator.translate(&self.session, core_packet);
            }
            Err(e) => log_failure(&self.session, "TrackedWaypoint", &e),
        }
    }

    fn handle_sound_entity(&self, data: &mut Bytes) {
        match self.read::<ClientboundSoundEntityPacket>(data) {
            Ok(pkt) => JavaSoundEntityTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SoundEntity", &e),
        }
    }

    fn handle_sound(&self, data: &mut Bytes) {
        match self.read::<ClientboundSoundPacket>(data) {
            Ok(pkt) => JavaSoundTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Sound", &e),
        }
    }

    fn handle_stop_sound(&self, data: &mut Bytes) {
        match self.read::<ClientboundStopSoundPacket>(data) {
            Ok(pkt) => JavaStopSoundTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "StopSound", &e),
        }
    }

    fn handle_player_look_at(&self, data: &mut Bytes) {
        match self.read::<ClientboundPlayerLookAtPacket>(data) {
            Ok(pkt) => JavaPlayerLookAtTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "PlayerLookAt", &e),
        }
    }

    fn handle_set_entity_link(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetEntityLinkPacket>(data) {
            Ok(pkt) => JavaSetEntityLinkTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetEntityLink", &e),
        }
    }

    fn handle_teleport_entity(&self, data: &mut Bytes) {
        match self.read::<ClientboundTeleportEntityPacket>(data) {
            Ok(pkt) => JavaTeleportEntityTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "TeleportEntity", &e),
        }
    }

    fn handle_transfer(&self, data: &mut Bytes) {
        match self.read::<ClientboundTransferPacket>(data) {
            Ok(pkt) => JavaTransferPacketTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Transfer", &e),
        }
    }

    // === Block update packet handlers ===

    fn handle_block_update(&self, data: &mut Bytes) {
        match self.read::<ClientboundBlockUpdatePacket>(data) {
            Ok(pkt) => JavaBlockUpdateTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "BlockUpdate", &e),
        }
    }

    fn handle_block_entity_data(&self, data: &mut Bytes) {
        match self.read::<ClientboundBlockEntityDataPacket>(data) {
            Ok(pkt) => JavaBlockEntityDataTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "BlockEntityData", &e),
        }
    }

    fn handle_block_event(&self, data: &mut Bytes) {
        match self.read::<ClientboundBlockEventPacket>(data) {
            Ok(pkt) => JavaBlockEventTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "BlockEvent", &e),
        }
    }

    fn handle_section_blocks_update(&self, data: &mut Bytes) {
        match self.read::<ClientboundSectionBlocksUpdatePacket>(data) {
            Ok(pkt) => JavaSectionBlocksUpdateTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SectionBlocksUpdate", &e),
        }
    }

    fn handle_set_entity_data(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetEntityDataPacket>(data) {
            Ok(pkt) => JavaSetEntityDataTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetEntityData", &e),
        }
    }

    fn handle_set_equipment(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetEquipmentPacket>(data) {
            Ok(pkt) => JavaSetEquipmentTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetEquipment", &e),
        }
    }

    fn handle_set_passengers(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetPassengersPacket>(data) {
            Ok(pkt) => JavaSetPassengersTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetPassengers", &e),
        }
    }

    fn handle_take_item_entity(&self, data: &mut Bytes) {
        match self.read::<ClientboundTakeItemEntityPacket>(data) {
            Ok(pkt) => JavaTakeItemEntityTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "TakeItemEntity", &e),
        }
    }

    fn handle_container_close(&self, data: &mut Bytes) {
        match self.read::<ClientboundContainerClosePacket>(data) {
            Ok(pkt) => JavaContainerCloseTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ContainerClose", &e),
        }
    }

    fn handle_container_set_content(&self, data: &mut Bytes) {
        match self.read::<ClientboundContainerSetContentPacket>(data) {
            Ok(pkt) => JavaContainerSetContentTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ContainerSetContent", &e),
        }
    }

    fn handle_container_set_slot(&self, data: &mut Bytes) {
        match self.read::<ClientboundContainerSetSlotPacket>(data) {
            Ok(pkt) => {
                JavaContainerSetSlotTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "ContainerSetSlot", &e),
        }
    }

    fn handle_open_screen(&self, data: &mut Bytes) {
        match self.read::<ClientboundOpenScreenPacket>(data) {
            Ok(pkt) => JavaOpenScreenTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "OpenScreen", &e),
        }
    }

    fn handle_open_sign_editor(&self, data: &mut Bytes) {
        match self.read::<ClientboundOpenSignEditorPacket>(data) {
            Ok(pkt) => JavaOpenSignEditorTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "OpenSignEditor", &e),
        }
    }

    fn handle_cooldown(&self, data: &mut Bytes) {
        match self.read::<ClientboundCooldownPacket>(data) {
            Ok(pkt) => JavaCooldownTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Cooldown", &e),
        }
    }

    fn handle_low_disk_space_warning(&self, data: &mut Bytes) {
        match self.read::<ClientboundLowDiskSpaceWarningPacket>(data) {
            Ok(pkt) => JavaLowDiskSpaceWarningTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "LowDiskSpaceWarning", &e),
        }
    }

    /// Ported from: org/geysermc/geyser/translator/protocol/java/JavaGameRuleValuesTranslator.java
    fn handle_game_rule_values(&self, data: &mut Bytes) {
        match self.read::<ClientboundGameRuleValuesPacket>(data) {
            Ok(pkt) => self.session.game_rule_handler().on_gamerules_received(&self.session, &pkt),
            Err(e) => log_failure(&self.session, "GameRuleValues", &e),
        }
    }

    fn handle_custom_payload(&self, data: &mut Bytes) {
        match self.read::<ClientboundCustomPayloadPacket>(data) {
            Ok(pkt) => JavaCustomPayloadTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "CustomPayload", &e),
        }
    }

    fn handle_boss_event(&self, data: &mut Bytes) {
        match self.read::<ClientboundBossEventPacket>(data) {
            Ok(pkt) => JavaBossEventTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "BossEvent", &e),
        }
    }

    fn handle_level_event(&self, data: &mut Bytes) {
        match self.read::<ClientboundLevelEventPacket>(data) {
            Ok(pkt) => JavaLevelEventTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "LevelEvent", &e),
        }
    }

    fn handle_level_particles(&self, data: &mut Bytes) {
        match self.read::<ClientboundLevelParticlesPacket>(data) {
            Ok(pkt) => JavaLevelParticlesTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "LevelParticles", &e),
        }
    }

    fn handle_entity_position_sync(&self, data: &mut Bytes) {
        match self.read::<ClientboundEntityPositionSyncPacket>(data) {
            Ok(pkt) => JavaEntityPositionSyncTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "EntityPositionSync", &e),
        }
    }

    fn handle_update_attributes(&self, data: &mut Bytes) {
        match self.read::<ClientboundUpdateAttributesPacket>(data) {
            Ok(pkt) => JavaUpdateAttributesTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "UpdateAttributes", &e),
        }
    }

    // === Scoreboard packet handlers ===

    fn handle_reset_score(&self, data: &mut Bytes) {
        match self.read::<ClientboundResetScorePacket>(data) {
            Ok(pkt) => JavaResetScoreTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ResetScore", &e),
        }
    }

    fn handle_set_display_objective(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetDisplayObjectivePacket>(data) {
            Ok(pkt) => JavaSetDisplayObjectiveTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetDisplayObjective", &e),
        }
    }

    fn handle_set_objective(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetObjectivePacket>(data) {
            Ok(pkt) => JavaSetObjectiveTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetObjective", &e),
        }
    }

    fn handle_set_score(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetScorePacket>(data) {
            Ok(pkt) => JavaSetScoreTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetScore", &e),
        }
    }

    fn handle_set_player_team(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetPlayerTeamPacket>(data) {
            Ok(pkt) => JavaSetPlayerTeamTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetPlayerTeam", &e),
        }
    }

    fn handle_resource_pack_push(&self, data: &mut Bytes) {
        match self.read::<ClientboundResourcePackPushPacket>(data) {
            Ok(pkt) => JavaResourcePackPushTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ResourcePackPush", &e),
        }
    }

    fn handle_select_advancements_tab(&self, data: &mut Bytes) {
        match self.read::<ClientboundSelectAdvancementsTabPacket>(data) {
            Ok(pkt) => JavaSelectAdvancementsTabTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SelectAdvancementsTab", &e),
        }
    }

    fn handle_block_changed_ack(&self, data: &mut Bytes) {
        match self.read::<ClientboundBlockChangedAckPacket>(data) {
            Ok(pkt) => JavaBlockChangedAckTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "BlockChangedAck", &e),
        }
    }

    fn handle_award_stats(&self, data: &mut Bytes) {
        match self.read::<ClientboundAwardStatsPacket>(data) {
            Ok(pkt) => JavaAwardStatsTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "AwardStats", &e),
        }
    }

    fn handle_commands(&self, data: &mut Bytes) {
        match self.read::<ClientboundCommandsPacket>(data) {
            Ok(pkt) => JavaCommandsTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "Commands", &e),
        }
    }

    fn handle_container_set_data(&self, data: &mut Bytes) {
        match self.read::<ClientboundContainerSetDataPacket>(data) {
            Ok(pkt) => JavaContainerSetDataTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ContainerSetData", &e),
        }
    }

    fn handle_open_book(&self, data: &mut Bytes) {
        match self.read::<ClientboundOpenBookPacket>(data) {
            Ok(pkt) => JavaOpenBookTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "OpenBook", &e),
        }
    }

    fn handle_set_cursor_item(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetCursorItemPacket>(data) {
            Ok(pkt) => JavaSetCursorItemTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "SetCursorItem", &e),
        }
    }

    fn handle_set_player_inventory(&self, data: &mut Bytes) {
        match self.read::<ClientboundSetPlayerInventoryPacket>(data) {
            Ok(pkt) => {
                JavaSetPlayerInventoryTranslator.translate(&self.session, pkt);
            }
            Err(e) => log_failure(&self.session, "SetPlayerInventory", &e),
        }
    }

    fn handle_start_configuration(&self, data: &mut Bytes) {
        match self.read::<ClientboundStartConfigurationPacket>(data) {
            Ok(_pkt) => {
                // Convert protocol packet to translator's expected format
                let translator_pkt = crate::translator::protocol::java::ClientboundStartConfigurationPacket;
                JavaStartConfigurationTranslator.translate(&self.session, translator_pkt);
            }
            Err(e) => log_failure(&self.session, "StartConfiguration", &e),
        }
    }

    fn handle_mount_screen_open(&self, data: &mut Bytes) {
        match self.read::<ClientboundMountScreenOpenPacket>(data) {
            Ok(pkt) => JavaMountScreenOpenTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "MountScreenOpen", &e),
        }
    }

    fn handle_merchant_offers(&self, data: &mut Bytes) {
        match self.read::<ClientboundMerchantOffersPacket>(data) {
            Ok(pkt) => JavaMerchantOffersTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "MerchantOffers", &e),
        }
    }

    fn handle_clear_dialog(&self, data: &mut Bytes) {
        match self.read::<ClientboundClearDialogPacket>(data) {
            Ok(pkt) => JavaClearDialogTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ClearDialog", &e),
        }
    }

    fn handle_show_dialog_game(&self, data: &mut Bytes) {
        match self.read::<ClientboundShowDialogGamePacket>(data) {
            Ok(pkt) => JavaShowDialogGameTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ShowDialogGame", &e),
        }
    }

    fn handle_server_links(&self, data: &mut Bytes) {
        match self.read::<ClientboundServerLinksPacket>(data) {
            Ok(pkt) => JavaServerLinksTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "ServerLinks", &e),
        }
    }

    /// The texts above and below the player list, which only the one in [`crate::extras`] shows
    fn handle_tab_list(&self, data: &mut Bytes) {
        let Some(list) = &self.session.extras().player_list else { return };
        match self.read::<ClientboundTabListPacket>(data) {
            Ok(pkt) => list.set_texts(pkt),
            Err(e) => log_failure(&self.session, "TabList", &e),
        }
    }

    fn handle_cookie_request(&self, data: &mut Bytes) {
        match self.read::<ClientboundCookieRequestPacket>(data) {
            Ok(pkt) => JavaCookieRequestTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "CookieRequest", &e),
        }
    }

    fn handle_store_cookie(&self, data: &mut Bytes) {
        match self.read::<ClientboundStoreCookiePacket>(data) {
            Ok(pkt) => JavaStoreCookieTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "StoreCookie", &e),
        }
    }

    // === Recipe and advancement packet handlers ===

    fn handle_recipe_book_add(&self, data: &mut Bytes) {
        match self.read::<ClientboundRecipeBookAddPacket>(data) {
            Ok(pkt) => JavaRecipeBookAddTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "RecipeBookAdd", &e),
        }
    }

    fn handle_recipe_book_remove(&self, data: &mut Bytes) {
        match self.read::<ClientboundRecipeBookRemovePacket>(data) {
            Ok(pkt) => JavaRecipeBookRemoveTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "RecipeBookRemove", &e),
        }
    }

    fn handle_update_advancements(&self, data: &mut Bytes) {
        match self.read::<ClientboundUpdateAdvancementsPacket>(data) {
            Ok(pkt) => JavaUpdateAdvancementsTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "UpdateAdvancements", &e),
        }
    }

    fn handle_update_recipes(&self, data: &mut Bytes) {
        match self.read::<ClientboundUpdateRecipesPacket>(data) {
            Ok(pkt) => JavaUpdateRecipesTranslator.translate(&self.session, pkt),
            Err(e) => log_failure(&self.session, "UpdateRecipes", &e),
        }
    }
}

#[cfg(test)]
mod dispatch_tests {
    use super::*;

    /// A packet without a handler is only logged, so nobody would see that one is missing.
    #[tokio::test]
    async fn packets_come_to_their_translator() {
        let session = Arc::new(GeyserSession::for_test().await);
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
        let id = registry.get_clientbound_id::<ClientboundSetChunkCacheCenterPacket>().unwrap();
        assert_ne!(session.last_chunk_position(), Some((3, 5)));
        JavaPacketHandler::new(session.clone()).handle_packet(RawPacket::new(id, Bytes::from_static(&[3, 5])));
        assert_eq!(session.last_chunk_position(), Some((3, 5)));

        assert_eq!(HANDLERS.iter().flatten().count(), 117);
    }

    #[tokio::test]
    async fn handing_over_a_packet_does_not_allocate() {
        let handler = JavaPacketHandler::new(Arc::new(GeyserSession::for_test().await));
        let registry = MINECRAFT_CODEC.get_registry(ProtocolState::Game).unwrap();
        let id = registry.get_clientbound_id::<ClientboundSetChunkCacheCenterPacket>().unwrap();
        let handle = |data: Bytes| {
            let packet = RawPacket::new(id, data);
            crate::test_allocator::allocations(|| handler.handle_packet(packet))
        };
        handle(Bytes::from_static(&[3, 5]));
        // To share bytes that are in the program itself costs nothing, unlike those of the server
        let expected = handle(Bytes::from_static(&[3, 5]));
        assert_eq!(handle(vec![3, 5].into()), expected);
    }
}
