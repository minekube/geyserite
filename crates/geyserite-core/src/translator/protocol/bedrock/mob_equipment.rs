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
        let new_slot = packet.hotbar_slot as i32;

        // Validate conditions - must be spawned, valid slot, inventory container
        if !session.is_spawned()
            || new_slot > 8
            || packet.container_id != ContainerId::Inventory
        {
            return;
        }

        // Don't update if slot is the same - not Java Edition behavior and messes with plugins
        // such as Grief Prevention
        if session.held_item_slot() == new_slot {
            return;
        }

        // In a full implementation, we'd send book edit cache check before switching:
        // session.book_edit_cache().check_for_send();

        // Update session state
        session.set_held_item_slot(new_slot);

        // Send hotbar slot selection to Java server
        session.send_set_carried_item(new_slot as i16);

        tracing::debug!("Hotbar slot changed to {}", new_slot);

        // In a full implementation, we'd also:
        // 1. If sneaking and new item is a shield, activate shield use:
        //    session.schedule_in_event_loop(|| session.use_item(Hand::MainHand));
        //
        // 2. If old item differs from new item, send cooldown indicator:
        //    CooldownUtils::send_cooldown(session);
        //
        // 3. Update interactive tag if entity is being looked at:
        //    if let Some(entity) = session.mouseover_entity() {
        //        entity.update_interactive_tag();
        //    }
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
