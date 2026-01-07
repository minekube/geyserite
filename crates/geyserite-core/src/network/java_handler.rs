//! Java (downstream) packet handler - handles packets from Java server
//!
//! This module handles packets received from the Java server and dispatches
//! them to the appropriate translators for conversion to Bedrock format.
//!
//! Packet IDs are looked up from the MINECRAFT_CODEC registry, not hardcoded.

use std::sync::Arc;

use bytes::Bytes;
use geyserite_protocol_java::packet::RawPacket;
use geyserite_protocol_java::packets::clientbound::*;
use geyserite_protocol_java::registry::MinecraftPacket;
use geyserite_protocol_java::state::ProtocolState;
use geyserite_protocol_java::MINECRAFT_CODEC;
use tracing::{debug, warn};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::translator::protocol::java::{
    GameEvent, GameEventPacket, JavaGameMode, WinGameValue,
    JavaAddEntityTranslator,
    JavaAnimateTranslator,
    JavaChangeDifficultyTranslator,
    JavaChunkBatchFinishedTranslator,
    JavaClearTitlesTranslator,
    JavaDamageEventTranslator,
    JavaDisconnectTranslator,
    JavaDisguisedChatTranslator,
    JavaEntityEventTranslator,
    JavaForgetLevelChunkTranslator,
    JavaGameEventTranslator,
    JavaHurtAnimationTranslator,
    JavaInitializeBorderTranslator,
    JavaKeepAliveTranslator,
    JavaLoginTranslator,
    JavaMoveEntityPosRotTranslator,
    JavaMoveEntityPosTranslator,
    JavaMoveEntityRotTranslator,
    JavaPingTranslator,
    JavaPlayerAbilitiesTranslator,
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
    JavaSetActionBarTextTranslator,
    JavaSetBorderCenterTranslator,
    JavaSetBorderLerpSizeTranslator,
    JavaSetBorderSizeTranslator,
    JavaSetBorderWarningDelayTranslator,
    JavaSetBorderWarningDistanceTranslator,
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
    JavaSoundTranslator,
    JavaStopSoundTranslator,
    JavaSystemChatTranslator,
    JavaTeleportEntityTranslator,
    JavaTickingStateTranslator,
    JavaTickingStepTranslator,
    JavaUpdateMobEffectTranslator,
    JavaUpdateTagsTranslator,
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
        if Some(id) == registry.get_clientbound_id::<ClientboundAddEntityPacket>() {
            self.handle_add_entity(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundAnimatePacket>() {
            self.handle_animate(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundKeepAlivePacket>() {
            self.handle_keep_alive(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLoginPacket>() {
            self.handle_login(&mut data);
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
        } else if Some(id) == registry.get_clientbound_id::<ClientboundForgetLevelChunkPacket>() {
            self.handle_forget_level_chunk(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundLevelChunkWithLightPacket>() {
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
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerPositionPacket>() {
            self.handle_player_position(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundPlayerRotationPacket>() {
            self.handle_player_rotation(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMoveEntityPosPacket>() {
            self.handle_move_entity_pos(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMoveEntityPosRotPacket>() {
            self.handle_move_entity_pos_rot(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundMoveEntityRotPacket>() {
            self.handle_move_entity_rot(&mut data);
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
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetTitleTextPacket>() {
            self.handle_set_title_text(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetSubtitleTextPacket>() {
            self.handle_set_subtitle_text(&mut data);
        } else if Some(id) == registry.get_clientbound_id::<ClientboundSetActionBarTextPacket>() {
            self.handle_set_action_bar_text(&mut data);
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
        } else {
            // Unknown or unhandled packet
            debug!("Unhandled Java packet ID: 0x{:02X}", id);
        }
    }

    // === Packet handlers ===

    fn handle_add_entity(&self, data: &mut Bytes) {
        match ClientboundAddEntityPacket::deserialize(data) {
            Ok(pkt) => JavaAddEntityTranslator.translate(&self.session, pkt),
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

    fn handle_player_position(&self, data: &mut Bytes) {
        match ClientboundPlayerPositionPacket::deserialize(data) {
            Ok(pkt) => JavaPlayerPositionTranslator.translate(&self.session, pkt),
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

    fn handle_move_entity_rot(&self, data: &mut Bytes) {
        match ClientboundMoveEntityRotPacket::deserialize(data) {
            Ok(pkt) => JavaMoveEntityRotTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode MoveEntityRot packet: {}", e),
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
            Ok(pkt) => JavaChunkBatchFinishedTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ChunkBatchFinished packet: {}", e),
        }
    }

    fn handle_chunk_batch_start(&self, data: &mut Bytes) {
        match ClientboundChunkBatchStartPacket::deserialize(data) {
            Ok(_pkt) => {
                // Empty packet - just signals start of batch
                debug!("Chunk batch started");
            }
            Err(e) => warn!("Failed to decode ChunkBatchStart packet: {}", e),
        }
    }

    fn handle_forget_level_chunk(&self, data: &mut Bytes) {
        match ClientboundForgetLevelChunkPacket::deserialize(data) {
            Ok(pkt) => JavaForgetLevelChunkTranslator.translate(&self.session, pkt),
            Err(e) => warn!("Failed to decode ForgetLevelChunk packet: {}", e),
        }
    }

    fn handle_level_chunk_with_light(&self, data: &mut Bytes) {
        match ClientboundLevelChunkWithLightPacket::deserialize(data) {
            Ok(pkt) => {
                use crate::level::bedrock_dimension::BedrockDimension;
                use crate::registry::BlockRegistries;
                use crate::session::cache::ChunkPosition;
                use crate::translator::protocol::java::level_chunk::JavaLevelChunkWithLightTranslator;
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

                // Biome lookup: Java biome palette ID -> Bedrock biome ID
                // Java chunks use a palette system where IDs reference registry entries
                // For now we pass through IDs directly since most biomes share the same ID
                // between Java and Bedrock. Full implementation would lookup from
                // BiomeIdentifiers using the biome name from registry.
                let biome_lookup = |java_id: i32| -> i32 {
                    // Clamp to valid Bedrock biome ID range
                    java_id.clamp(0, 255)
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

                    debug!("Translated and sent chunk ({}, {})", pkt.x, pkt.z);
                } else {
                    warn!("Failed to translate chunk ({}, {})", pkt.x, pkt.z);
                }
            }
            Err(e) => warn!("Failed to decode LevelChunkWithLight packet: {}", e),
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
}
