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
    use bedrockrs_proto::v786::packets::UpdateBlockPacket;
    use bedrockrs_proto::v786::types::NetworkBlockPosition;
    use bedrockrs_proto::v786::GamePackets;

    // Layer 0 is the main block layer
    let update_packet = UpdateBlockPacket {
        block_position: NetworkBlockPosition {
            x: pos.x,
            y: pos.y as u32, // Bedrock uses unsigned Y
            z: pos.z,
        },
        block_runtime_id: bedrock_block_id,
        flags: 0b0011, // FLAG_NETWORK | FLAG_PRIORITY
        layer: 0,
    };

    session.queue_upstream_packet(GamePackets::UpdateBlock(update_packet));
}

/// Send UpdateBlockPacket for the waterlogged layer
fn send_waterlogged_update(
    session: &GeyserSession,
    pos: &BlockPosition,
    java_state: i32,
) {
    use crate::registry::BlockRegistries;
    use bedrockrs_proto::v786::packets::UpdateBlockPacket;
    use bedrockrs_proto::v786::types::NetworkBlockPosition;
    use bedrockrs_proto::v786::GamePackets;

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
    let update_packet = UpdateBlockPacket {
        block_position: NetworkBlockPosition {
            x: pos.x,
            y: pos.y as u32,
            z: pos.z,
        },
        block_runtime_id: water_runtime_id,
        flags: 0b0011, // FLAG_NETWORK | FLAG_PRIORITY
        layer: 1,      // Liquid layer
    };

    session.queue_upstream_packet(GamePackets::UpdateBlock(update_packet));
}

/// Check if we should play a block place sound
///
/// The Java server doesn't send block place sounds, so we need to
/// generate them client-side when we detect the block placement.
fn check_place_sound(session: &GeyserSession, _packet: &ClientboundBlockUpdatePacket) {
    // TODO: Implement block place sound detection
    // 1. Check if session.last_block_place_position matches packet position
    // 2. Verify the placed block matches what the player was holding
    // 3. Send LevelSoundEventPacket with PLACE sound
    // 4. Clear the last_block_place_position
}

/// Check if we should play a block interaction sound
///
/// Some blocks (like doors, trapdoors, buttons) make sounds when interacted with.
fn check_interact_sound(session: &GeyserSession, _packet: &ClientboundBlockUpdatePacket) {
    // TODO: Implement interaction sound detection
    // 1. Check if session.last_interaction_block_position matches packet position
    // 2. Check if session.is_interacting()
    // 3. Play appropriate interaction sound based on block type
    // 4. Clear interaction state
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
