//! UI inventory updater for container GUIs
//!
//! Ported from: org/geysermc/geyser/inventory/updater/UIInventoryUpdater.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/updater/UIInventoryUpdater.java

use super::inventory_updater::DefaultInventoryUpdater;
use super::InventoryUpdater;
use crate::inventory::Inventory;
use crate::session::GeyserSession;
use crate::translator::inventory::InventoryTranslator;
use crate::translator::item::ItemTranslator;
use bedrock_protocol_rs::packet::InventorySlotPacket;
use once_cell::sync::Lazy;

/// Inventory updater for UI-based containers
///
/// Sends individual slot packets to the UI container
pub struct UIInventoryUpdater;

/// Singleton instance
pub static INSTANCE: Lazy<UIInventoryUpdater> = Lazy::new(|| UIInventoryUpdater);

impl InventoryUpdater for UIInventoryUpdater {
    fn update_inventory(
        &self,
        translator: &dyn InventoryTranslator,
        session: &GeyserSession,
        inventory: &Inventory,
    ) {
        // Call parent implementation to update player inventory
        DefaultInventoryUpdater.update_inventory(translator, session, inventory);

        // Update all container slots
        for i in 0..translator.size() {
            let bedrock_slot = translator.java_slot_to_bedrock(i as i32);
            if bedrock_slot == 50 {
                continue;
            }

            let item = inventory.get_item(i);
            let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
            let slot_packet = InventorySlotPacket::new(
                1, // UI container ID
                bedrock_slot as u32,
                bedrock_item.to_item_data(),
            );
            session.send_packet(&slot_packet);
        }
    }

    fn update_slot(
        &self,
        translator: &dyn InventoryTranslator,
        session: &GeyserSession,
        inventory: &Inventory,
        java_slot: usize,
    ) -> bool {
        // Check parent implementation first
        if DefaultInventoryUpdater.update_slot(translator, session, inventory, java_slot) {
            return true;
        }

        // Update container slot
        let item = inventory.get_item(java_slot);
        let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
        let slot_packet = InventorySlotPacket::new(
            1, // UI container ID
            translator.java_slot_to_bedrock(java_slot as i32) as u32,
            bedrock_item.to_item_data(),
        );
        session.send_packet(&slot_packet);
        true
    }
}
