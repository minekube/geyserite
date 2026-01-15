//! Single chest inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/SingleChestInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest/SingleChestInventoryTranslator.java

use crate::inventory::Inventory;
use crate::session::GeyserSession;

/// Translator for single chest inventories (27 slots)
pub struct SingleChestInventoryTranslator;

impl SingleChestInventoryTranslator {
    pub fn new() -> Self {
        Self
    }

    pub fn prepare_inventory(&self, _session: &mut GeyserSession, _inventory: &Inventory) {
        // TODO: Prepare Bedrock inventory for single chest
        // - Create container with CONTAINER type
        // - Set size to 27 slots
        // - Set position to chest block location
    }

    pub fn open_inventory(&self, _session: &mut GeyserSession, _inventory: &Inventory) {
        // TODO: Send ContainerOpenPacket for single chest
    }

    pub fn close_inventory(&self, _session: &mut GeyserSession, _inventory: &Inventory) {
        // TODO: Send ContainerClosePacket
    }
}

impl Default for SingleChestInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}
