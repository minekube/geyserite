//! Bedrock block pick request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockPickRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockBlockPickRequestTranslator.java
//!
//! Handles block pick requests (middle-click to get block in creative)

use crate::entity::class::item_frame_at;
use crate::extras::actions;
use crate::level::block::BlockState;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::block_utils::JAVA_AIR_STATE_ID;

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
        if actions::run(session, session.extras().actions.pick_block) {
            return;
        }
        let ServerboundBlockPickRequestPacket { x, y, z, include_data, .. } = packet;
        let state = BlockState::from_java_id(session.get_block_at(x, y, z));
        if state.java_id() == JAVA_AIR_STATE_ID {
            // The client has item frames as blocks
            if let Some(item_frame) = item_frame_at(session, (x, y, z)) {
                session.send_pick_item_from_entity(item_frame.entity_id(), include_data);
            }
            return;
        }
        let has_block_entity = state.block().is_some_and(|block| block.block_entity_type().is_some());
        session.send_pick_item_from_block(x, y, z, include_data && has_block_entity);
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
        let packet = ServerboundBlockPickRequestPacket { x: 0, y: 64, z: 0, include_data: true, hotbar_slot: 0 };
        assert!(packet.include_data);
    }
}
