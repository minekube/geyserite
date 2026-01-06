//! Java respawn translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaRespawnTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaRespawnTranslator.java
//!
//! Handles respawn/dimension change packets from the Java server.

use bedrockrs_proto::v786::enums::{GameType, LevelEvent as BedrockLevelEvent};
use bedrockrs_proto::v786::packets::{LevelEventPacket, SetPlayerGameTypePacket};
use bedrockrs_proto::v786::GamePackets;
use vek::Vec3;

use geyserite_protocol_java::packets::clientbound::ClientboundRespawnPacket;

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

        tracing::debug!(
            "Respawn packet: dimension={}, game_mode={}, is_debug={}, is_flat={}, keep_metadata={}, keep_attributes={}",
            packet.dimension_name,
            packet.game_mode,
            packet.is_debug,
            packet.is_flat,
            keep_metadata,
            keep_attributes
        );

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
        session.set_spawned(false);

        // Close any open inventory
        session.close_inventory();

        // Convert game mode
        let bedrock_game_mode = match packet.game_mode {
            0 => GameType::Survival,
            1 => GameType::Creative,
            2 => GameType::Adventure,
            3 => GameType::Spectator,
            _ => GameType::Survival,
        };

        // Update session game mode
        session.set_game_mode(packet.game_mode as u32);

        // Send game type to Bedrock client
        let set_game_type = SetPlayerGameTypePacket {
            player_game_type: bedrock_game_mode,
        };
        session.queue_upstream_packet(GamePackets::SetPlayerGameType(set_game_type));

        // Clear weather effects
        // Bedrock handles weather per-dimension differently
        // On dimension change, we should reset weather state
        let stop_rain = LevelEventPacket {
            event_id: BedrockLevelEvent::StopRaining as i32,
            position: Vec3::zero(),
            data: 0,
        };
        session.queue_upstream_packet(GamePackets::LevelEvent(stop_rain));

        let stop_thunder = LevelEventPacket {
            event_id: BedrockLevelEvent::StopThunderstorm as i32,
            position: Vec3::zero(),
            data: 0,
        };
        session.queue_upstream_packet(GamePackets::LevelEvent(stop_thunder));

        // Check if this is a dimension change
        let current_dimension = session.dimension().unwrap_or_default();
        let is_dimension_change = current_dimension != packet.dimension_name;

        if is_dimension_change {
            tracing::info!(
                "Dimension change from '{}' to '{}'",
                current_dimension,
                packet.dimension_name
            );

            // Update session dimension tracking
            session.set_dimension(packet.dimension_name.clone());

            // Reset chunk cache for new dimension
            {
                let mut chunk_cache = session.chunk_cache().write();
                chunk_cache.clear();
            }

            // Clear active jukebox records for the old dimension
            session.world_cache().clear_active_records();

            // Remove all entities except the player
            {
                let mut entity_cache = session.entity_cache().write();
                entity_cache.clear_non_player_entities();
            }

            // Get target Bedrock dimension
            let new_bedrock_dim = dimension_to_bedrock_id(&packet.dimension_name);
            let current_bedrock_dim = session.bedrock_dimension();

            // If switching between dimensions with same Bedrock ID (e.g., custom dimensions),
            // we need to do a fake switch through a temporary dimension first.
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
    use bedrockrs_proto::v786::packets::{ChangeDimensionPacket, StopSoundPacket, PlayerActionPacket};
    use bedrockrs_proto::v786::types::{ActorRuntimeID, NetworkBlockPosition};
    use bedrockrs_proto::v786::enums::PlayerActionType;
    use bedrockrs_proto::v786::GamePackets;

    // Position during dimension switch - use max Y to avoid collision issues
    let pos = vek::Vec3::new(0.0f32, i16::MAX as f32, 0.0f32);

    // Send the dimension change packet
    let change_packet = ChangeDimensionPacket {
        dimension_id: bedrock_dimension,
        position: pos,
        respawn: true,
        loading_screen_id: None,
    };

    session.queue_upstream_packet(GamePackets::ChangeDimension(change_packet));

    // Stop all sounds during dimension switch
    let stop_sound = StopSoundPacket {
        sound_name: String::new(),
        stop_all_sounds: true,
        stop_music_legacy: false,
    };

    session.queue_upstream_packet(GamePackets::StopSound(stop_sound));

    // Send dimension change acknowledgement
    // Required by Bedrock 1.19.50+ before chunks are sent
    let zero_pos = NetworkBlockPosition { x: 0, y: 0, z: 0 };
    let ack_packet = PlayerActionPacket {
        player_runtime_id: ActorRuntimeID(session.player_entity().base().entity_id() as u64),
        action: PlayerActionType::ChangeDimensionAck,
        block_position: zero_pos.clone(),
        result_pos: zero_pos,
        face: 0,
    };

    session.queue_upstream_packet(GamePackets::PlayerAction(ack_packet));

    // Mark player as not spawned until new chunks arrive
    session.set_spawned(false);

    tracing::debug!("Sent ChangeDimensionPacket to Bedrock dimension {}", bedrock_dimension);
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

/// Get a temporary dimension for fake switching
///
/// When switching between dimensions with the same Bedrock ID,
/// we need to go through a temporary dimension first.
fn get_temporary_dimension(current: i32, target: i32) -> i32 {
    // Pick a dimension that's different from both current and target
    match (current, target) {
        (0, _) | (_, 0) => 1, // Use Nether as temp
        (1, _) | (_, 1) => 2, // Use End as temp
        _ => 0, // Use Overworld as temp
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
