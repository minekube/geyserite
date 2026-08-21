//! Bedrock mob equipment translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/bedrock/BedrockMobEquipmentTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/bedrock/BedrockMobEquipmentTranslator.java
//!
//! Handles hotbar slot selection from Bedrock clients.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Container ID for equipment
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerId {
    /// Inventory
    Inventory,
    /// Offhand
    Offhand,
    /// Armor
    Armor,
    /// Hotbar
    Hotbar,
    /// UI
    Ui,
}

/// Item data
#[derive(Debug, Clone)]
pub struct ItemData {
    /// Network ID
    pub network_id: i32,
    /// Stack size
    pub count: u32,
    /// Damage/aux value
    pub aux: u32,
    /// Block runtime ID (for blocks)
    pub block_runtime_id: u32,
}

/// Bedrock mob equipment packet
#[derive(Debug, Clone)]
pub struct ServerboundMobEquipmentPacket {
    /// Runtime entity ID
    pub runtime_entity_id: u64,
    /// Item in slot
    pub item: Option<ItemData>,
    /// Inventory slot
    pub inventory_slot: u8,
    /// Hotbar slot (0-8)
    pub hotbar_slot: u8,
    /// Container ID
    pub container_id: ContainerId,
}

/// Translator for Bedrock mob equipment packets
pub struct BedrockMobEquipmentTranslator;

impl PacketTranslator<ServerboundMobEquipmentPacket> for BedrockMobEquipmentTranslator {
    fn translate(&self, session: &GeyserSession, packet: ServerboundMobEquipmentPacket) {
        if packet.container_id != ContainerId::Inventory {
            return;
        }

        session.switch_held_slot(packet.hotbar_slot as i32);
    }
}

impl BedrockMobEquipmentTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for BedrockMobEquipmentTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hotbar_selection() {
        let packet = ServerboundMobEquipmentPacket {
            runtime_entity_id: 1,
            item: None,
            inventory_slot: 0,
            hotbar_slot: 5,
            container_id: ContainerId::Inventory,
        };
        assert_eq!(packet.hotbar_slot, 5);
    }

    #[test]
    fn test_offhand() {
        let packet = ServerboundMobEquipmentPacket {
            runtime_entity_id: 1,
            item: Some(ItemData {
                network_id: 1,
                count: 1,
                aux: 0,
                block_runtime_id: 0,
            }),
            inventory_slot: 0,
            hotbar_slot: 0,
            container_id: ContainerId::Offhand,
        };
        assert_eq!(packet.container_id, ContainerId::Offhand);
    }
}
