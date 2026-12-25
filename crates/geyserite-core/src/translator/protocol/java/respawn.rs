//! Java respawn translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRespawnTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRespawnTranslator.java
//!
//! Handles respawn/dimension change packets from the Java server.

use bedrock_protocol_rs::packet::{
    level_events, GameType, LevelEventPacket, SetPlayerGameTypePacket,
};
use bedrock_protocol_rs::types::Vector3f;

use geyserite_protocol_java::packets::clientbound::ClientboundRespawnPacket;

use crate::entity::base::Vec3f;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translates Java respawn packets
///
/// When the Java server sends a respawn packet (death respawn or dimension change),
/// we need to:
/// 1. Reset player state
/// 2. Update game mode
/// 3. Handle dimension changes
pub struct JavaRespawnTranslator;

impl PacketTranslator<ClientboundRespawnPacket> for JavaRespawnTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundRespawnPacket) {
        // Extract keep flags from data_kept byte
        // Bit 0 (0x01): Keep metadata
        // Bit 1 (0x02): Keep attributes
        let keep_metadata = (packet.data_kept & 0x01) != 0;
        let keep_attributes = (packet.data_kept & 0x02) != 0;

        // Check if this is a dimension change
        let current_dimension = session.dimension().unwrap_or_default();
        let is_dimension_change = current_dimension != packet.dimension_name;

        tracing::debug!(
            "Respawn packet: dimension={}, game_mode={}, is_debug={}, is_flat={}, keep_metadata={}, keep_attributes={}, is_dimension_change={}",
            packet.dimension_name,
            packet.game_mode,
            packet.is_debug,
            packet.is_flat,
            keep_metadata,
            keep_attributes,
            is_dimension_change
        );

        // During initial login, the Java server sends a Respawn packet to finalize state.
        // If the player is already spawned AND there's no dimension change, this is just
        // a state sync packet - don't reset the spawn state or it will break the client.
        // Ported fix: Check if this is the initial Respawn after StartGame
        if !is_dimension_change && session.is_spawned() {
            tracing::debug!(
                "Skipping respawn processing - player already spawned in same dimension"
            );

            // Still update game mode if changed
            let bedrock_game_mode = GameType::from_id(packet.game_mode as i32);
            if session.game_mode() != packet.game_mode as u32 {
                session.set_game_mode(packet.game_mode as u32);
                let set_game_type = SetPlayerGameTypePacket::new(bedrock_game_mode.id());
                session.send_packet(&set_game_type);
            }

            // Send player loaded acknowledgement
            send_player_loaded(session);
            return;
        }

        // Reset player state if not keeping metadata
        if !keep_metadata {
            // Reset entity metadata to defaults
            let player = session.player_entity();
            // Clear entity flags back to defaults
            player.base().reset_flags();
            tracing::debug!("Resetting player metadata");
        }

        // Reset attributes if not keeping
        if !keep_attributes {
            // Reset health to max, etc.
            let player = session.player_entity();
            player.reset_attributes();
            tracing::debug!("Resetting player attributes");
        }

        // Mark player as not spawned until we receive new position
        // Only do this for actual respawns (death) or dimension changes
        session.set_spawned(false);

        // Reset player velocity on respawn
        {
            let player = session.player_entity();
            player.base().set_motion(Vec3f::zero());
            player.set_last_tick_end_velocity(Vec3f::zero());
        }

        // Close any open inventory
        session.set_current_inventory(None);

        // Convert game mode
        let bedrock_game_mode = GameType::from_id(packet.game_mode as i32);

        // Update session game mode
        session.set_game_mode(packet.game_mode as u32);

        // Send game type to Bedrock client
        let set_game_type = SetPlayerGameTypePacket::new(bedrock_game_mode.id());
        session.send_packet(&set_game_type);

        // Clear weather effects
        // Bedrock handles weather per-dimension differently
        // On dimension change, we should reset weather state
        let stop_rain = LevelEventPacket::new(level_events::STOP_RAIN, Vector3f::default(), 0);
        session.send_packet(&stop_rain);

        let stop_thunder =
            LevelEventPacket::new(level_events::STOP_THUNDER, Vector3f::default(), 0);
        session.send_packet(&stop_thunder);

        if is_dimension_change {
            let current_dimension = session.dimension().unwrap_or_default();
            tracing::info!(
                "Dimension change from '{}' to '{}'",
                current_dimension,
                packet.dimension_name
            );

            // Update session dimension tracking
            session.set_dimension(packet.dimension_name.clone());

            // So the time doesn't accelerate while chunks are loading in the new dimension.
            // Ported from: JavaRespawnTranslator.java - session.resetTimeParameters()
            session.world_cache().reset_time_parameters(session);

            // Reset chunk cache for new dimension
            {
                let mut chunk_cache = session.chunk_cache().write();
                chunk_cache.clear();
            }

            // Clear active jukebox records for the old dimension
            session.world_cache().clear_active_records();

            // Drop the world border's collision placeholder entity references before removing
            // entities - matches Java's `EntityCache.removeAllEntities()` (called from
            // `DimensionUtils.switchDimension()`), which calls
            // `session.getWorldBorder().clearCollision()` first. See `WorldBorder::clear_collision`
            // for why no explicit despawn packet is needed here.
            session.world_border().clear_collision();

            // Remove all entities except the player
            let removed_entities = {
                let mut entity_cache = session.entity_cache().write();
                entity_cache.clear_non_player_entities()
            };
            for entity in removed_entities {
                session.waypoint_remove_entity(entity.as_ref());
                // Ported from: `FireworkEntity.despawnEntity()` override, same as
                // JavaRemoveEntitiesTranslator's call site - dimension changes despawn every
                // non-player entity too.
                if entity.java_entity_type() == Some(crate::entity::JavaEntityType::FireworkRocket) {
                    session.despawn_firework_rocket(entity.geyser_id());
                }
            }

            // Get target Bedrock dimension
            let new_bedrock_dim = dimension_to_bedrock_id(&packet.dimension_name);
            let current_bedrock_dim = session.bedrock_dimension();

            // If switching between dimensions with same Bedrock ID (e.g., custom dimensions),
            // Bedrock requires switching through an intermediate dimension first.
            if current_bedrock_dim == new_bedrock_dim {
                let temp_dim = get_temporary_dimension(current_bedrock_dim, new_bedrock_dim);
                send_change_dimension(session, temp_dim);
            }

            // Send the actual dimension change
            send_change_dimension(session, new_bedrock_dim);

            // Update session's tracked Bedrock dimension
            session.set_bedrock_dimension(new_bedrock_dim);
        }

        tracing::info!(
            "Player respawned in dimension '{}' with game mode {}",
            packet.dimension_name,
            packet.game_mode
        );

        // Send player loaded packet to Java server to acknowledge respawn
        // This tells the server we're ready for world data
        send_player_loaded(session);
    }
}

/// Send player loaded packet to Java server
///
/// Based on ServerboundPlayerLoadedPacket in Java
fn send_player_loaded(session: &GeyserSession) {
    // The player loaded packet has no data - it's just an acknowledgement
    session.send_player_loaded();
    tracing::debug!("Sent player loaded acknowledgement to Java server");
}

/// Send ChangeDimensionPacket to the Bedrock client
///
/// This tells the client to switch to a new dimension.
fn send_change_dimension(session: &GeyserSession, bedrock_dimension: i32) {
    use bedrock_protocol_rs::packet::{
        ChangeDimensionPacket, PlayerActionPacket, PlayerActionType, StopSoundPacket,
    };

    // Position during dimension switch - use max Y to avoid collision issues
    let pos = Vector3f::new(0.0f32, i16::MAX as f32, 0.0f32);

    // Send the dimension change packet
    let change_packet = ChangeDimensionPacket::new(bedrock_dimension, pos, true);
    session.send_packet(&change_packet);

    // Stop all sounds during dimension switch
    let stop_sound = StopSoundPacket::stop_all();
    session.send_packet(&stop_sound);

    // Send dimension change acknowledgement
    // Required by Bedrock 1.19.50+ before chunks are sent
    // Use geyser_id() (Bedrock runtime entity ID), not entity_id() (Java entity ID)
    let ack_packet = PlayerActionPacket::new(
        session.player_entity().geyser_id(),
        PlayerActionType::DimensionChangeSuccess,
    );
    session.send_packet(&ack_packet);

    // Mark player as not spawned until new chunks arrive
    session.set_spawned(false);

    tracing::debug!(
        "Sent ChangeDimensionPacket to Bedrock dimension {}",
        bedrock_dimension
    );
}

/// Convert Java dimension name to Bedrock dimension ID
///
/// Returns the Bedrock dimension ID:
/// - 0 = Overworld
/// - 1 = Nether
/// - 2 = End
fn dimension_to_bedrock_id(dimension: &str) -> i32 {
    match dimension {
        "minecraft:overworld" => 0,
        "minecraft:the_nether" => 1,
        "minecraft:the_end" => 2,
        _ => 0, // Default to overworld for custom dimensions
    }
}

/// Get an intermediate dimension for same-ID dimension switches.
///
/// When switching between Java dimensions that map to the same Bedrock ID,
/// Bedrock requires going through a different dimension first (intermediate switch).
fn get_temporary_dimension(current: i32, target: i32) -> i32 {
    // Pick a dimension that's different from both current and target
    match (current, target) {
        (0, _) | (_, 0) => 1, // Use Nether as temp
        (1, _) | (_, 1) => 2, // Use End as temp
        _ => 0,               // Use Overworld as temp
    }
}

impl JavaRespawnTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaRespawnTranslator {
    fn default() -> Self {
        Self::new()
    }
}
