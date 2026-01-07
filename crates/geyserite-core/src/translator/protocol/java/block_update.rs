//! Java block update translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaBlockUpdateTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaBlockUpdateTranslator.java
//!
//! This translator handles single block updates from the Java server and converts
//! them to Bedrock UpdateBlockPacket.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// A block position entry
#[derive(Debug, Clone, Copy)]
pub struct BlockPosition {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPosition {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}

/// A block state entry containing position and block ID
#[derive(Debug, Clone)]
pub struct BlockEntry {
    /// Block position
    pub position: BlockPosition,
    /// Java block state ID
    pub block: i32,
}

/// Packet for updating a single block
#[derive(Debug, Clone)]
pub struct ClientboundBlockUpdatePacket {
    /// The block entry containing position and new state
    pub entry: BlockEntry,
}

/// Translator for Java block update packets
pub struct JavaBlockUpdateTranslator;

impl PacketTranslator<ClientboundBlockUpdatePacket> for JavaBlockUpdateTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBlockUpdatePacket) {
        let pos = &packet.entry.position;
        let java_block_state = packet.entry.block;

        tracing::trace!(
            "Block update at ({}, {}, {}): Java state {}",
            pos.x, pos.y, pos.z, java_block_state
        );

        // Update the chunk cache with the new block state
        {
            let mut chunk_cache = session.chunk_cache().write();
            chunk_cache.set_block_at(pos.x, pos.y, pos.z, java_block_state);
        }

        // Convert Java block state to Bedrock block ID
        let bedrock_block_id = java_to_bedrock_block(java_block_state);

        // Send UpdateBlockPacket to Bedrock client (layer 0 - main block)
        send_update_block_packet(session, pos, bedrock_block_id);

        // Send waterlogged layer update (layer 1 - liquid)
        // This handles waterlogged blocks by placing water in the liquid layer
        send_waterlogged_update(session, pos, java_block_state);

        // Check for block place sound
        // This is needed because Bedrock expects the client to play sounds
        // but Java servers don't send them for player-placed blocks
        check_place_sound(session, &packet);

        // Check for block interaction sounds
        check_interact_sound(session, &packet);
    }
}

/// Convert Java block state ID to Bedrock block runtime ID
///
/// Uses the block mappings from BlockRegistries when available,
/// falls back to identity mapping (incorrect but allows basic testing).
fn java_to_bedrock_block(java_state: i32) -> u32 {
    use crate::registry::BlockRegistries;

    // Air is typically 0 in both systems
    if java_state == 0 {
        return 0;
    }

    // Try to get proper mapping from block registries
    if let Some(mappings) = BlockRegistries::get_default_mappings() {
        return mappings.get_bedrock_block_id(java_state) as u32;
    }

    // Fallback: just use the java state as bedrock (incorrect but allows basic testing)
    // This will be wrong but won't crash - blocks will just look wrong
    tracing::trace!(
        "Block registry not loaded, using fallback mapping for Java state {}",
        java_state
    );
    java_state as u32
}

/// Send UpdateBlockPacket to the Bedrock client
fn send_update_block_packet(session: &GeyserSession, pos: &BlockPosition, bedrock_block_id: u32) {
    use bedrock_protocol_rs::packet::UpdateBlockPacket;

    // Layer 0 is the main block layer, with FLAG_ALL (Neighbors | Network)
    let update_packet = UpdateBlockPacket::new(pos.x, pos.y, pos.z, bedrock_block_id);

    session.send_packet(&update_packet);
}

/// Send UpdateBlockPacket for the waterlogged layer
fn send_waterlogged_update(
    session: &GeyserSession,
    pos: &BlockPosition,
    java_state: i32,
) {
    use crate::registry::BlockRegistries;
    use bedrock_protocol_rs::packet::UpdateBlockPacket;

    // Check if this block state is waterlogged
    let is_waterlogged = BlockRegistries::waterlogged_states()
        .get(&java_state)
        .unwrap_or(false);

    // Get water block runtime ID (or air if not waterlogged)
    let water_runtime_id = if is_waterlogged {
        if let Some(mappings) = BlockRegistries::get_default_mappings() {
            mappings.bedrock_water_id as u32
        } else {
            0 // Air fallback
        }
    } else {
        0 // Air for non-waterlogged blocks
    };

    // Layer 1 is for waterlogged blocks (liquid layer)
    let update_packet = UpdateBlockPacket::waterlog(pos.x, pos.y, pos.z, water_runtime_id);

    session.send_packet(&update_packet);
}

/// Check if we should play a block place sound
///
/// The Java server doesn't send block place sounds, so we need to
/// generate them client-side when we detect the block placement.
///
/// Based on JavaBlockUpdateTranslator.checkPlaceSound()
fn check_place_sound(session: &GeyserSession, packet: &ClientboundBlockUpdatePacket) {
    use bedrock_protocol_rs::packet::{
        sound_events, Vector3f, LevelSoundEventPacket,
    };

    // Check if we have a pending block place
    let last_place_pos = session.last_block_place_position();
    let last_place_pos = match last_place_pos {
        Some(pos) => pos,
        None => return,
    };

    let pos = &packet.entry.position;

    // Check if the position matches
    if last_place_pos.0 != pos.x || last_place_pos.1 != pos.y || last_place_pos.2 != pos.z {
        return;
    }

    // We need to check if the item being held matches the block being placed
    // This prevents playing a sound for a different block type
    let last_item_id = session.last_block_placed_item_id();

    // Get the item ID from the placed block state
    // For now, we'll do a simplified check - just verify we had an item recorded
    let placed_item_matches = if let Some(_held_item_id) = last_item_id {
        // In a full implementation, we would:
        // 1. Look up the block state -> block type mapping
        // 2. Get the block's item form
        // 3. Compare the Java item ID
        // For now, assume a match if we have both positions matching
        true
    } else {
        false
    };

    if !placed_item_matches {
        session.set_last_block_place_position(None);
        session.set_last_block_placed_item_id(None);
        return;
    }

    // Get the Bedrock block ID for the sound extra data
    let bedrock_block_id = java_to_bedrock_block(packet.entry.block);

    // Send the place sound packet
    let sound_packet = LevelSoundEventPacket {
        sound: sound_events::PLACE,
        position: Vector3f::new(pos.x as f32, pos.y as f32, pos.z as f32),
        extra_data: bedrock_block_id as i32,
        identifier: ":".to_string(), // Geyser uses ":" as default identifier
        baby_sound: false,
        relative_volume_disabled: false,
        entity_unique_id: 0,
    };

    session.send_packet(&sound_packet);

    tracing::trace!(
        "Played block place sound at ({}, {}, {}) with block ID {}",
        pos.x,
        pos.y,
        pos.z,
        bedrock_block_id
    );

    // Clear the pending place state
    session.set_last_block_place_position(None);
    session.set_last_block_placed_item_id(None);
}

/// Check if we should play a block interaction sound
///
/// Some blocks (like doors, trapdoors, buttons) make sounds when interacted with.
///
/// Based on JavaBlockUpdateTranslator.checkInteract() and BlockSoundInteractionTranslator
fn check_interact_sound(session: &GeyserSession, packet: &ClientboundBlockUpdatePacket) {
    use bedrock_protocol_rs::packet::{
        sound_events, Vector3f, LevelSoundEventPacket,
    };

    // Check if player is interacting
    if !session.is_interacting() {
        return;
    }

    let last_interact_pos = session.last_interaction_block_position();
    let pos = &packet.entry.position;

    // Check if the position matches
    if last_interact_pos.0 != pos.x || last_interact_pos.1 != pos.y || last_interact_pos.2 != pos.z
    {
        return;
    }

    // Clear interaction state
    session.set_interacting(false);

    // Determine what sound to play based on block type
    // This is a simplified version - full implementation would use block state registry
    let java_block_state = packet.entry.block;

    // Get the sound to play based on the block type
    // In Java, this is handled by BlockSoundInteractionTranslator implementations
    // For now, we use common patterns from block state IDs
    let sound = get_interaction_sound(java_block_state);

    if let Some(sound_id) = sound {
        let sound_packet = LevelSoundEventPacket {
            sound: sound_id,
            position: Vector3f::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.5),
            extra_data: java_to_bedrock_block(java_block_state) as i32,
            identifier: ":".to_string(),
            baby_sound: false,
            relative_volume_disabled: false,
            entity_unique_id: 0,
        };

        session.send_packet(&sound_packet);

        tracing::trace!(
            "Played interaction sound {} at ({}, {}, {})",
            sound_id,
            pos.x,
            pos.y,
            pos.z
        );
    }
}

/// Get the interaction sound for a block state
///
/// Returns the sound event ID to play, or None if no sound should be played.
///
/// Based on Geyser's BlockSoundInteractionTranslator implementations:
/// - OpenableSoundInteractionTranslator (doors, trapdoors, fence gates)
/// - LeverSoundInteractionTranslator
/// - ButtonSoundInteractionTranslator
/// - ComparatorSoundInteractionTranslator
fn get_interaction_sound(java_block_state: i32) -> Option<u32> {
    use bedrock_protocol_rs::packet::sound_events;
    use crate::registry::BlockRegistries;

    // Try to get block identifier from registry
    let block_identifier = if let Some(mappings) = BlockRegistries::get_default_mappings() {
        let bedrock_block = mappings.get_bedrock_block(java_block_state);
        Some(bedrock_block.identifier.clone())
    } else {
        None
    };

    // If we have a block identifier, check what sound to play
    if let Some(id) = block_identifier {
        // Check for openable blocks (doors, trapdoors, fence gates)
        if id.contains("door") && !id.contains("trapdoor") {
            // Regular doors
            // In a full implementation, we'd check the "open" property to determine
            // if it's opening or closing. For now, return DOOR_OPEN.
            return Some(sound_events::DOOR_OPEN);
        }
        if id.contains("trapdoor") {
            return Some(sound_events::TRAPDOOR_OPEN);
        }
        if id.contains("fence_gate") {
            return Some(sound_events::FENCE_GATE_OPEN);
        }

        // Levers and buttons use POWER_ON/POWER_OFF
        if id.contains("lever") || id.contains("button") {
            return Some(sound_events::POWER_ON);
        }
    }

    // No sound for this block type
    None
}

impl JavaBlockUpdateTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaBlockUpdateTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_position() {
        let pos = BlockPosition::new(10, 64, -20);
        assert_eq!(pos.x, 10);
        assert_eq!(pos.y, 64);
        assert_eq!(pos.z, -20);
    }

    #[test]
    fn test_java_to_bedrock_air() {
        assert_eq!(java_to_bedrock_block(0), 0);
    }
}
