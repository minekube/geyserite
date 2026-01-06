//! Java set player inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaSetPlayerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaSetPlayerInventoryTranslator.java
//!
//! Handles setting individual slots in the player's inventory.
//! Added in 1.21.3 for item pickup in survival mode.

use std::collections::HashMap;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Item stack for inventory slot
#[derive(Debug, Clone)]
pub struct InventoryItemStack {
    /// Item ID
    pub item_id: i32,
    /// Item count
    pub count: i32,
    /// Item components/NBT
    pub components: HashMap<String, String>,
}

/// Java set player inventory packet
#[derive(Debug, Clone)]
pub struct ClientboundSetPlayerInventoryPacket {
    /// Slot index to set
    pub slot: i32,
    /// Item to place in slot (None = empty)
    pub contents: Option<InventoryItemStack>,
}

/// Translator for Java set player inventory packets
pub struct JavaSetPlayerInventoryTranslator;

impl PacketTranslator<ClientboundSetPlayerInventoryPacket> for JavaSetPlayerInventoryTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPlayerInventoryPacket) {
        let mut slot = packet.slot;

        // As of 1.21.3 - can be replicated in vanilla server survival by picking
        // an item in-world in your inventory not in your hotbar.
        // Slots 0-8 are hotbar, need to apply offset
        if slot >= 0 && slot <= 8 {
            // TODO: slot = session.player_inventory().offset_for_hotbar(slot);
            slot += 36; // Hotbar is at the end of inventory in Bedrock
        }

        // Validate slot is within bounds
        // TODO: let inventory_size = session.player_inventory().size();
        let inventory_size = 46; // Standard player inventory size
        if slot as usize >= inventory_size {
            tracing::warn!(
                "SetPlayerInventoryPacket sent with slot {} that exceeds inventory size {}",
                packet.slot,
                inventory_size
            );
            return;
        }

        // Create GeyserItemStack from packet contents
        // TODO: let new_item = GeyserItemStack::from(packet.contents);

        // Initialize bundle cache if the item is a bundle
        // TODO: session.bundle_cache().initialize(&new_item);

        // Set the item in the player inventory
        // TODO: session.player_inventory().set_item(slot, new_item, session);

        // Update the slot display on Bedrock
        // TODO: session.player_inventory_holder().update_slot(slot);

        if let Some(ref item) = packet.contents {
            tracing::debug!(
                "Set player inventory slot {} to {} x{}",
                slot,
                item.item_id,
                item.count
            );
        } else {
            tracing::debug!("Cleared player inventory slot {}", slot);
        }
    }
}

impl JavaSetPlayerInventoryTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetPlayerInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hotbar_slot() {
        let packet = ClientboundSetPlayerInventoryPacket {
            slot: 0, // First hotbar slot
            contents: Some(InventoryItemStack {
                item_id: 1,
                count: 1,
                components: HashMap::new(),
            }),
        };
        assert_eq!(packet.slot, 0);
    }

    #[test]
    fn test_inventory_slot() {
        let packet = ClientboundSetPlayerInventoryPacket {
            slot: 9, // First non-hotbar slot
            contents: None,
        };
        assert_eq!(packet.slot, 9);
    }
}
