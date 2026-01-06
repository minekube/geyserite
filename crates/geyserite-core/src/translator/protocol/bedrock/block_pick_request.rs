//! Bedrock block pick request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockPickRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockPickRequestTranslator.java
//!
//! Handles block pick requests (middle-click to get block in creative)

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Bedrock block pick request packet
#[derive(Debug, Clone)]
pub struct ServerboundBlockPickRequestPacket {
    /// Block position X
    pub x: i32,
    /// Block position Y
    pub y: i32,
    /// Block position Z
    pub z: i32,
    /// Include block entity data (NBT)
    pub include_data: bool,
    /// Hotbar slot to place item in
    pub hotbar_slot: u8,
}

/// Translator for Bedrock block pick request packets
pub struct BedrockBlockPickRequestTranslator;

impl PacketTranslator<ServerboundBlockPickRequestPacket> for BedrockBlockPickRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundBlockPickRequestPacket) {
        // Get the block at the requested position from chunk cache
        let chunk_cache = session.chunk_cache().read();
        let block_state = chunk_cache.get_block_at(packet.x, packet.y, packet.z);
        drop(chunk_cache);

        // If block is air, might be an item frame (entity in Java but block in Bedrock)
        if block_state == 0 {
            // Check for item frame entity at this position
            let entity_cache = session.entity_cache().read();
            if let Some(entity) = entity_cache.get_entity_at_position(packet.x, packet.y, packet.z) {
                // Found an entity at this position - likely an item frame
                let java_id = entity.entity_id();
                drop(entity_cache);

                session.send_pick_item_from_entity(java_id, packet.include_data);
                tracing::debug!(
                    "Block pick at air -> item frame entity {}",
                    java_id
                );
                return;
            }
            return;
        }

        // Determine if we should include NBT data
        // Only include data if CTRL is held and block has block entity
        let include_data = packet.include_data;

        // Send pick item packet to Java server
        session.send_pick_item_from_block(packet.x, packet.y, packet.z, include_data);

        tracing::debug!(
            "Block pick at ({}, {}, {}) include_data={}",
            packet.x,
            packet.y,
            packet.z,
            include_data
        );
    }
}

impl BedrockBlockPickRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockBlockPickRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ServerboundBlockPickRequestPacket {
            x: 0,
            y: 64,
            z: 0,
            include_data: true,
            hotbar_slot: 0,
        };
        assert!(packet.include_data);
    }
}
