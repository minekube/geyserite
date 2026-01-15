//! Double chest inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/DoubleChestInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest/DoubleChestInventoryTranslator.java

use crate::inventory::Inventory;
use crate::session::GeyserSession;

/// Translator for double chest inventories (54 slots)
pub struct DoubleChestInventoryTranslator;

impl DoubleChestInventoryTranslator {
    pub fn new() -> Self {
        Self
    }

    pub fn prepare_inventory(&self, _session: &mut GeyserSession, _inventory: &Inventory) {
        // TODO: Prepare Bedrock inventory for double chest
        // - Create container with CONTAINER type
        // - Set size to 54 slots
        // - Set position to chest block location
        // - Handle connected chest positioning
    }

    pub fn open_inventory(&self, _session: &mut GeyserSession, _inventory: &Inventory) {
        // TODO: Send ContainerOpenPacket for double chest
    }

    pub fn close_inventory(&self, _session: &mut GeyserSession, _inventory: &Inventory) {
        // TODO: Send ContainerClosePacket
    }
}

impl Default for DoubleChestInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}
