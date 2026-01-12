//! Base inventory updater for syncing player inventory
//!
//! Ported from: org/geysermc/geyser/inventory/updater/InventoryUpdater.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/updater/InventoryUpdater.java

use crate::inventory::Inventory;
use crate::session::GeyserSession;
use crate::translator::inventory::InventoryTranslator;
use crate::translator::item::ItemTranslator;
use bedrock_protocol_rs::packet::{InventoryContentPacket, InventorySlotPacket};

/// Base inventory updater that syncs player inventory (slots 9-44)
///
/// Subclasses implement specific container update strategies
pub trait InventoryUpdater {
    /// Update the entire inventory
    ///
    /// Default implementation sends the player's inventory (hotbar + main inventory)
    fn update_inventory(
        &self,
        translator: &dyn InventoryTranslator,
        session: &GeyserSession,
        inventory: &Inventory,
    ) {
        // Collect items for player inventory (36 slots)
        let mut bedrock_items = Vec::with_capacity(36);

        for i in 0..36 {
            // Hotbar is at indices 9-17 in Java, but 27-35 in the array
            // Main inventory is at indices 18-44 in Java, but 0-26 in the array
            let offset = if i < 9 { 27 } else { -9 };
            let java_slot = translator.size() as i32 + i as i32 + offset;
            let item = inventory.get_item(java_slot as usize);
            let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
            bedrock_items.push(bedrock_item.to_item_data());
        }

        let content_packet = InventoryContentPacket::with_contents(0, bedrock_items);
        session.send_packet(&content_packet);
    }

    /// Update a single slot
    ///
    /// Default implementation handles player inventory slots only
    fn update_slot(
        &self,
        translator: &dyn InventoryTranslator,
        session: &GeyserSession,
        inventory: &Inventory,
        java_slot: usize,
    ) -> bool {
        if java_slot >= translator.size() {
            let item = inventory.get_item(java_slot);
            let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
            let slot_packet = InventorySlotPacket::new(
                0,
                translator.java_slot_to_bedrock(java_slot as i32) as u32,
                bedrock_item.to_item_data(),
            );
            session.send_packet(&slot_packet);
            return true;
        }
        false
    }
}

/// Default inventory updater implementation
pub struct DefaultInventoryUpdater;

impl InventoryUpdater for DefaultInventoryUpdater {
    // Uses default trait implementations
}
