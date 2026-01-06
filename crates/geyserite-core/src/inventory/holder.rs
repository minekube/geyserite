//! Inventory holder - combines inventory with its translator
//!
//! Ported from: org/geysermc/geyser/inventory/Inventory.java (holder concept)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/Inventory.java
//!
//! The holder wraps an inventory along with its translator reference,
//! providing a unified interface for inventory operations.

use std::sync::Arc;

use parking_lot::RwLock;

use super::{GeyserItemStack, Inventory};
use crate::session::GeyserSession;
use crate::translator::inventory::InventoryTranslator;

/// Holds an inventory along with its translator
///
/// This combines the inventory state with the appropriate translator,
/// making it easy to perform operations that require both.
pub struct InventoryHolder {
    /// The actual inventory
    inventory: RwLock<Inventory>,
    /// The translator for this inventory type
    translator: Arc<dyn InventoryTranslator>,
}

impl InventoryHolder {
    /// Create a new inventory holder
    pub fn new(inventory: Inventory, translator: Arc<dyn InventoryTranslator>) -> Self {
        Self {
            inventory: RwLock::new(inventory),
            translator,
        }
    }

    /// Get a read lock on the inventory
    pub fn inventory(&self) -> parking_lot::RwLockReadGuard<'_, Inventory> {
        self.inventory.read()
    }

    /// Get a write lock on the inventory
    pub fn inventory_mut(&self) -> parking_lot::RwLockWriteGuard<'_, Inventory> {
        self.inventory.write()
    }

    /// Get the translator
    pub fn translator(&self) -> &Arc<dyn InventoryTranslator> {
        &self.translator
    }

    /// Get the inventory size
    pub fn size(&self) -> usize {
        self.inventory.read().size()
    }

    /// Get the Java container ID
    pub fn java_id(&self) -> i32 {
        self.inventory.read().java_id()
    }

    /// Set an item in the inventory
    pub fn set_item(&self, slot: usize, item: GeyserItemStack) {
        self.inventory.write().set_item(slot, item);
    }

    /// Get an item from the inventory
    pub fn get_item(&self, slot: usize) -> GeyserItemStack {
        self.inventory.read().get_item(slot).clone()
    }

    /// Update a single slot (sends packet to client)
    pub fn update_slot(&self, session: &GeyserSession, slot: usize) {
        let inventory = self.inventory.read();
        self.translator.update_slot(session, &inventory, slot);
    }

    /// Update the entire inventory (sends packets to client)
    pub fn update_inventory(&self, session: &GeyserSession) {
        let inventory = self.inventory.read();
        self.translator.update_inventory(session, &inventory);
    }

    /// Set the state ID
    pub fn set_state_id(&self, state_id: i32) {
        self.inventory.write().set_state_id(state_id);
    }

    /// Get the state ID
    pub fn state_id(&self) -> i32 {
        self.inventory.read().state_id()
    }

    /// Update a container property (furnace progress, brewing stand fuel, etc.)
    ///
    /// Based on Java's Inventory.setProperty() method.
    /// Properties are things like cook time, fuel level, etc.
    pub fn update_property(&self, property: i32, value: i32) {
        let mut inventory = self.inventory.write();
        inventory.set_property(property, value);
        // TODO: Send property update packet to Bedrock client
        // The translator should handle this based on the inventory type
    }

    /// Get a container property
    pub fn get_property(&self, property: i32) -> i32 {
        self.inventory.read().get_property(property)
    }
}
