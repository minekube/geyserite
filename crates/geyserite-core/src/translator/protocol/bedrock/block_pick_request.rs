//! Bedrock block pick request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockPickRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockPickRequestTranslator.java
//!
//! Handles block pick requests (middle-click to get block in creative)

use crate::entity::Entity;
use crate::level::block::BlockState;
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
        let position = (packet.x, packet.y, packet.z);
        let state = session.chunk_cache().read().get_block_at(packet.x, packet.y, packet.z);
        if state == 0 {
            // The client thinks that item frames are blocks, but they are entities on Java
            let frame = session.item_frame_cache().read().get(position);
            if let Some(frame) = frame {
                session.send_pick_item_from_entity(frame.entity_id(), packet.include_data);
            }
            return;
        }
        // Holding down CTRL
        let block = BlockState::from_java_id(state).block();
        let has_block_entity = block.is_some_and(|block| block.block_entity_type().is_some());
        let include_data = packet.include_data && has_block_entity;
        session.send_pick_item_from_block(packet.x, packet.y, packet.z, include_data);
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
