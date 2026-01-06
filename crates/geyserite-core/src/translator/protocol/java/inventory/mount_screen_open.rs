//! Java mount screen open translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaMountScreenOpenTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaMountScreenOpenTranslator.java
//!
//! Handles opening mount (horse, llama, camel, etc.) inventory screens.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Accepted horse armor items
pub const HORSE_ARMORS: &[&str] = &[
    "minecraft:horsearmorleather",
    "minecraft:horsearmoriron",
    "minecraft:horsearmorgold",
    "minecraft:horsearmordiamond",
    "minecraft:copper_horse_armor",
    "minecraft:netherite_horse_armor",
];

/// Accepted nautilus armor items
pub const NAUTILUS_ARMORS: &[&str] = &[
    "minecraft:copper_nautilus_armor",
    "minecraft:iron_nautilus_armor",
    "minecraft:golden_nautilus_armor",
    "minecraft:diamond_nautilus_armor",
    "minecraft:netherite_nautilus_armor",
];

/// Java mount screen open packet
#[derive(Debug, Clone)]
pub struct ClientboundMountScreenOpenPacket {
    /// Container ID
    pub container_id: i32,
    /// Entity ID of the mount
    pub entity_id: i32,
    /// Slot count
    pub slot_count: i32,
}

/// Translator for Java mount screen open packets
pub struct JavaMountScreenOpenTranslator;

impl PacketTranslator<ClientboundMountScreenOpenPacket> for JavaMountScreenOpenTranslator {
    fn translate(&self, _session: &GeyserSession, packet: ClientboundMountScreenOpenPacket) {
        // Get the mount entity
        // TODO: let entity = session.entity_cache().entity_by_java_id(packet.entity_id);
        // if entity.is_none() { return; }

        // Build UpdateEquipPacket for Bedrock
        // This tells Bedrock which items can go in which slots (saddle, armor, carpet)

        // Determine slot configuration based on entity type:
        // - Llama: saddle slot + carpet slot + (strength * 3) chest slots if chested
        // - Donkey/Mule: saddle slot + 15 chest slots if chested
        // - Camel: saddle slot + 15 chest slots if chested
        // - Horse: saddle slot + armor slot
        // - Skeleton/Zombie Horse: saddle slot only (no armor)
        // - Nautilus: saddle slot + nautilus armor slot

        // TODO: Build NBT with slot configuration
        // TODO: Send UpdateEquipPacket
        // TODO: Create Container inventory and open it

        tracing::debug!(
            "Opening mount inventory for entity {} with {} slots",
            packet.entity_id,
            packet.slot_count
        );
    }
}

impl JavaMountScreenOpenTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaMountScreenOpenTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundMountScreenOpenPacket {
            container_id: 1,
            entity_id: 123,
            slot_count: 2,
        };
        assert_eq!(packet.entity_id, 123);
    }
}
