//! Bedrock entity pick request translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockEntityPickRequestTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockEntityPickRequestTranslator.java
//!
//! Handles entity pick requests (middle-click on entity in creative)

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Bedrock entity pick request packet
#[derive(Debug, Clone)]
pub struct ServerboundEntityPickRequestPacket {
    /// Runtime entity ID
    pub runtime_entity_id: u64,
    /// Hotbar slot to place spawn egg
    pub hotbar_slot: u8,
    /// Include entity data (NBT)
    pub with_data: bool,
}

/// Translator for Bedrock entity pick request packets
pub struct BedrockEntityPickRequestTranslator;

impl PacketTranslator<ServerboundEntityPickRequestPacket> for BedrockEntityPickRequestTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundEntityPickRequestPacket) {
        // Only works in creative mode (instabuild)
        // As of Java Edition 1.19.3, this packet is only accepted in creative
        if !session.instabuild() {
            tracing::trace!(
                "Entity pick ignored - not in creative mode"
            );
            return;
        }

        // Get entity by Geyser runtime ID
        let entity_cache = session.entity_cache().read();
        if let Some(entity) = entity_cache.get_entity_by_geyser_id(packet.runtime_entity_id) {
            let java_id = entity.entity_id();
            drop(entity_cache);

            // Send pick item from entity packet to Java server
            // The with_data flag is sent but Java Edition doesn't actually use it anymore
            session.send_pick_item_from_entity(java_id, packet.with_data);

            tracing::debug!(
                "Entity pick: runtime_id={} -> java_id={}, with_data={}",
                packet.runtime_entity_id,
                java_id,
                packet.with_data
            );
        } else {
            tracing::warn!(
                "Entity pick for unknown entity {}",
                packet.runtime_entity_id
            );
        }
    }
}

impl BedrockEntityPickRequestTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockEntityPickRequestTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_pick() {
        let packet = ServerboundEntityPickRequestPacket {
            runtime_entity_id: 123,
            hotbar_slot: 0,
            with_data: true,
        };
        assert!(packet.with_data);
    }
}
