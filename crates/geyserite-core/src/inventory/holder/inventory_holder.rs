//! Inventory holder - combines inventory with its translator
//!
//! Ported from: org/geysermc/geyser/inventory/InventoryHolder.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/InventoryHolder.java
//!
//! The holder wraps an inventory along with its translator reference,
//! providing a unified interface for inventory operations.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use parking_lot::RwLock;

use crate::inventory::{GeyserItemStack, Inventory};
use crate::session::GeyserSession;
use crate::translator::inventory::InventoryTranslator;

/// Holds an inventory along with its translator
///
/// This combines the inventory state with the appropriate translator,
/// making it easy to perform operations that require both.
///
/// Based on Java's InventoryHolder which stores:
/// - The inventory itself
/// - The translator for that inventory type
/// - Whether the inventory is pending (waiting to be opened)
/// - Number of open attempts for virtual inventories
pub struct InventoryHolder {
    /// The actual inventory
    inventory: RwLock<Inventory>,
    /// The translator for this inventory type
    translator: Arc<dyn InventoryTranslator>,
    /// Whether this inventory is pending (waiting to be opened)
    ///
    /// It can be pending if:
    /// - This inventory was opened while another inventory was still open
    /// - Opening this inventory takes more time (e.g., virtual inventories)
    pending: AtomicBool,
    /// Stores the number of attempts to open virtual inventories
    ///
    /// Capped at 3, used to resolve container closing issues.
    /// See: https://github.com/GeyserMC/Geyser/issues/5426
    container_open_attempts: AtomicI32,
}

impl InventoryHolder {
    /// Create a new inventory holder
    pub fn new(inventory: Inventory, translator: Arc<dyn InventoryTranslator>) -> Self {
        Self {
            inventory: RwLock::new(inventory),
            translator,
            pending: AtomicBool::new(false),
            container_open_attempts: AtomicI32::new(0),
        }
    }

    /// Create a new pending inventory holder
    pub fn new_pending(inventory: Inventory, translator: Arc<dyn InventoryTranslator>) -> Self {
        Self {
            inventory: RwLock::new(inventory),
            translator,
            pending: AtomicBool::new(true),
            container_open_attempts: AtomicI32::new(0),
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
    /// Based on Java's InventoryHolder.updateProperty() method.
    /// Stores the property value and delegates to the translator to send
    /// the appropriate Bedrock packet.
    pub fn update_property(&self, session: &GeyserSession, property: i32, value: i32) {
        let mut inventory = self.inventory.write();
        inventory.set_property(property, value);
        // Delegate to the translator to send the property update packet
        self.translator.update_property(session, &mut inventory, property, value);
    }

    /// Get a container property
    pub fn get_property(&self, property: i32) -> i32 {
        self.inventory.read().get_property(property)
    }

    // ==================== Pending State ====================

    /// Check if this inventory is pending (waiting to be opened)
    pub fn is_pending(&self) -> bool {
        self.pending.load(Ordering::Acquire)
    }

    /// Set whether this inventory is pending
    pub fn set_pending(&self, pending: bool) {
        self.pending.store(pending, Ordering::Release);
    }

    /// Get the number of container open attempts
    pub fn container_open_attempts(&self) -> i32 {
        self.container_open_attempts.load(Ordering::Acquire)
    }

    /// Increment the container open attempts counter
    ///
    /// Returns the new value.
    pub fn increment_container_open_attempts(&self) -> i32 {
        self.container_open_attempts.fetch_add(1, Ordering::AcqRel) + 1
    }

    /// Reset container open attempts to 0
    pub fn reset_container_open_attempts(&self) {
        self.container_open_attempts.store(0, Ordering::Release);
    }

    // ==================== Open/Close Operations ====================

    /// Open the inventory
    ///
    /// This marks the inventory as no longer pending and displayed.
    pub fn open_inventory(&self, session: &GeyserSession) {
        let mut inventory = self.inventory.write();
        self.translator.open_inventory(session, &mut inventory);
        self.pending.store(false, Ordering::Release);
        inventory.set_displayed(true);
    }

    /// Close the inventory
    pub fn close_inventory(&self, session: &GeyserSession, force: bool) {
        let mut inventory = self.inventory.write();
        self.translator.close_inventory(session, &mut inventory, force);
    }

    /// Check if this inventory requires an opening delay
    ///
    /// Virtual inventories need time to spawn their fake entity/block.
    pub fn requires_opening_delay(&self, session: &GeyserSession) -> bool {
        let inventory = self.inventory.read();
        self.translator.requires_opening_delay(session, &inventory)
    }

    /// Prepare the inventory for opening
    ///
    /// Returns true if preparation succeeded.
    pub fn prepare_inventory(&self, session: &GeyserSession) -> bool {
        let mut inventory = self.inventory.write();
        self.translator.prepare_inventory(session, &mut inventory)
    }

    /// Get the Bedrock container ID
    pub fn bedrock_id(&self) -> i32 {
        self.inventory.read().bedrock_id()
    }

    /// Inherit state from an existing holder
    ///
    /// Used when replacing one inventory with another.
    pub fn inherit_from(&self, existing: &InventoryHolder) {
        let existing_inv = existing.inventory.read();
        let mut our_inv = self.inventory.write();

        // Mirror Bedrock ID
        our_inv.set_bedrock_id(existing_inv.bedrock_id());

        // Mirror other properties
        self.pending.store(existing.is_pending(), Ordering::Release);
        our_inv.set_displayed(existing_inv.is_displayed());
        our_inv.set_holder_position(existing_inv.holder_position());
        our_inv.set_holder_id(existing_inv.holder_id());
    }
}
