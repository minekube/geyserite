//! Player inventory implementation
//!
//! Ported from: org/geysermc/geyser/inventory/PlayerInventory.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/inventory/PlayerInventory.java

use super::inventory::Inventory;
use super::item_stack::GeyserItemStack;
use super::slot::{BedrockContainerSlot, ContainerSlotType};

/// Player inventory - 46 slots total
///
/// Layout:
/// - 0: Crafting output
/// - 1-4: Crafting grid (2x2)
/// - 5-8: Armor (helmet, chestplate, leggings, boots)
/// - 9-35: Main inventory (27 slots)
/// - 36-44: Hotbar (9 slots)
/// - 45: Offhand
pub struct PlayerInventory {
    /// Base inventory data
    inventory: Inventory,
    /// Currently held hotbar slot (0-8)
    held_item_slot: usize,
    /// Cursor item (held by mouse)
    cursor: GeyserItemStack,
}

impl PlayerInventory {
    /// Total player inventory size
    pub const SIZE: usize = 46;

    /// Crafting output slot
    pub const CRAFTING_OUTPUT: usize = 0;
    /// First crafting grid slot
    pub const CRAFTING_GRID_START: usize = 1;
    /// Last crafting grid slot
    pub const CRAFTING_GRID_END: usize = 4;
    /// First armor slot (helmet)
    pub const ARMOR_START: usize = 5;
    /// Last armor slot (boots)
    pub const ARMOR_END: usize = 8;
    /// First main inventory slot
    pub const MAIN_START: usize = 9;
    /// Last main inventory slot
    pub const MAIN_END: usize = 35;
    /// First hotbar slot
    pub const HOTBAR_START: usize = 36;
    /// Last hotbar slot
    pub const HOTBAR_END: usize = 44;
    /// Offhand slot
    pub const OFFHAND: usize = 45;

    /// Create a new player inventory
    pub fn new() -> Self {
        Self {
            inventory: Inventory::new(0, Self::SIZE, None),
            held_item_slot: 0,
            cursor: GeyserItemStack::EMPTY,
        }
    }

    /// The slots as Java numbers them
    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    /// Get the held item slot index (0-8)
    pub fn held_item_slot(&self) -> usize {
        self.held_item_slot
    }

    /// Set the held item slot
    pub fn set_held_item_slot(&mut self, slot: usize) {
        if slot < 9 {
            self.held_item_slot = slot;
        }
    }

    /// Get the cursor item
    pub fn cursor(&self) -> &GeyserItemStack {
        &self.cursor
    }

    /// Set the cursor item
    pub fn set_cursor(&mut self, item: GeyserItemStack) {
        self.cursor = item;
    }

    /// Get the item in the main hand
    pub fn item_in_hand(&self) -> &GeyserItemStack {
        let slot = Self::HOTBAR_START + self.held_item_slot;
        self.inventory.get_item(slot)
    }

    /// Set the item in the main hand
    pub fn set_item_in_hand(&mut self, item: GeyserItemStack) {
        let slot = Self::HOTBAR_START + self.held_item_slot;
        self.inventory.set_item(slot, item);
    }

    /// Get the offhand item
    pub fn offhand(&self) -> &GeyserItemStack {
        self.inventory.get_item(Self::OFFHAND)
    }

    /// Check if holding a specific item in either hand
    pub fn is_holding(&self, item_id: i32) -> bool {
        self.item_in_hand().is(item_id) || self.offhand().is(item_id)
    }

    /// Check if the player is holding a totem of undying in either hand
    ///
    /// Uses the item mappings to check the Java identifier.
    pub fn is_holding_totem(&self, item_mappings: &crate::translator::item::ItemMappings) -> bool {
        let main_hand_id = self.item_in_hand().java_id();
        let offhand_id = self.offhand().java_id();

        item_mappings.is_totem_of_undying(main_hand_id)
            || item_mappings.is_totem_of_undying(offhand_id)
    }

    /// Get armor items (helmet, chestplate, leggings, boots)
    pub fn armor(&self) -> [&GeyserItemStack; 4] {
        [
            self.inventory.get_item(5), // Helmet
            self.inventory.get_item(6), // Chestplate
            self.inventory.get_item(7), // Leggings
            self.inventory.get_item(8), // Boots
        ]
    }

    /// Get an item at a slot
    pub fn get_item(&self, slot: usize) -> &GeyserItemStack {
        self.inventory.get_item(slot)
    }

    /// Set an item at a slot
    pub fn set_item(&mut self, slot: usize, item: GeyserItemStack) {
        self.inventory.set_item(slot, item);
    }

    /// Clear a slot (set to empty)
    pub fn clear_slot(&mut self, slot: usize) {
        self.inventory.set_item(slot, GeyserItemStack::EMPTY);
    }

    /// Decrement the count of an item in a slot
    ///
    /// If the count goes to 0 or below, the slot is cleared.
    pub fn decrement_slot(&mut self, slot: usize, amount: i32) {
        let item = self.inventory.get_item(slot);
        if item.is_empty() {
            return;
        }

        let new_count = item.amount().saturating_sub(amount);
        if new_count <= 0 {
            self.inventory.set_item(slot, GeyserItemStack::EMPTY);
        } else {
            let mut new_item = item.clone();
            new_item.set_amount(new_count);
            self.inventory.set_item(slot, new_item);
        }
    }

    /// Get all items
    pub fn items(&self) -> &[GeyserItemStack] {
        self.inventory.items()
    }

    /// Get mutable items
    pub fn items_mut(&mut self) -> &mut [GeyserItemStack] {
        self.inventory.items_mut()
    }

    /// Get the offset for a hotbar slot (0-8)
    pub fn offset_for_hotbar(&self, slot: usize) -> usize {
        slot + Self::HOTBAR_START
    }

    /// Convert Java slot to Bedrock container slot
    pub fn java_slot_to_bedrock(&self, java_slot: usize) -> BedrockContainerSlot {
        match java_slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::CraftingOutput, 0),
            1..=4 => BedrockContainerSlot::new(ContainerSlotType::CraftingInput, java_slot as i32 - 1),
            5..=8 => BedrockContainerSlot::new(ContainerSlotType::Armor, java_slot as i32 - 5),
            9..=35 => BedrockContainerSlot::new(ContainerSlotType::Inventory, java_slot as i32 - 9),
            36..=44 => BedrockContainerSlot::new(ContainerSlotType::Hotbar, java_slot as i32 - 36),
            45 => BedrockContainerSlot::new(ContainerSlotType::Offhand, 0),
            _ => BedrockContainerSlot::new(ContainerSlotType::Container, java_slot as i32),
        }
    }

    /// Should not send container close for player inventory
    pub fn should_confirm_container_close(&self) -> bool {
        false
    }

    /// Get the Java inventory ID (always 0 for player)
    pub fn java_id(&self) -> i32 {
        0
    }

    /// Get the inventory size
    pub fn size(&self) -> usize {
        Self::SIZE
    }

    /// Get the state ID
    pub fn state_id(&self) -> i32 {
        self.inventory.state_id()
    }

    /// Set the state ID
    pub fn set_state_id(&mut self, state_id: i32) {
        self.inventory.set_state_id(state_id);
    }
}

impl Default for PlayerInventory {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for PlayerInventory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlayerInventory")
            .field("held_item_slot", &self.held_item_slot)
            .field("cursor_empty", &self.cursor.is_empty())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_player_inventory_creation() {
        let inv = PlayerInventory::new();
        assert_eq!(inv.size(), PlayerInventory::SIZE);
        assert_eq!(inv.held_item_slot(), 0);
        assert!(inv.cursor().is_empty());
    }

    #[test]
    fn test_held_item_slot() {
        let mut inv = PlayerInventory::new();
        inv.set_held_item_slot(5);
        assert_eq!(inv.held_item_slot(), 5);

        // Out of range should not change
        inv.set_held_item_slot(10);
        assert_eq!(inv.held_item_slot(), 5);
    }

    #[test]
    fn test_item_in_hand() {
        let mut inv = PlayerInventory::new();
        inv.set_held_item_slot(0);

        let item = GeyserItemStack::new(1, 64);
        inv.set_item(36, item); // Hotbar slot 0

        assert!(!inv.item_in_hand().is_empty());
        assert_eq!(inv.item_in_hand().java_id(), 1);
    }

    /// Ported from: `GeyserItemStack.sub()` behavior as used by
    /// `PlayerInventoryTranslator.translateRequest()`'s `DESTROY` case
    /// (`existingItem.sub(destroyAction.getCount())`) - a partial destroy leaves a reduced
    /// stack in the slot rather than clearing it.
    #[test]
    fn test_decrement_slot_partial_leaves_reduced_stack() {
        let mut inv = PlayerInventory::new();
        inv.set_item(36, GeyserItemStack::new(1, 64));

        inv.decrement_slot(36, 20);

        let item = inv.get_item(36);
        assert!(!item.is_empty());
        assert_eq!(item.amount(), 44);
        assert_eq!(item.java_id(), 1);
    }

    /// Destroying the entire stack (or more than it holds) must clear the slot to empty, not
    /// leave a zero/negative-count stack behind - matches Java's `GeyserItemStack` semantics
    /// where a stack that hits 0 becomes `GeyserItemStack.EMPTY`.
    #[test]
    fn test_decrement_slot_full_amount_clears_slot() {
        let mut inv = PlayerInventory::new();
        inv.set_item(36, GeyserItemStack::new(1, 64));

        inv.decrement_slot(36, 64);
        assert!(inv.get_item(36).is_empty());

        // Also verify over-destroying (more than the slot holds) doesn't panic or underflow.
        inv.set_item(37, GeyserItemStack::new(1, 5));
        inv.decrement_slot(37, 100);
        assert!(inv.get_item(37).is_empty());
    }

    /// Decrementing an already-empty slot must stay a no-op (matches Java's
    /// `PlayerInventoryTranslator.translateRequest()`, which never calls `sub()` on a slot it
    /// hasn't first checked via `checkNetId` - an empty slot has nothing meaningful to destroy).
    #[test]
    fn test_decrement_slot_empty_is_noop() {
        let mut inv = PlayerInventory::new();
        inv.decrement_slot(36, 5);
        assert!(inv.get_item(36).is_empty());
    }

    #[test]
    fn test_armor_slots() {
        let mut inv = PlayerInventory::new();

        inv.set_item(5, GeyserItemStack::new(310, 1)); // Diamond helmet
        inv.set_item(6, GeyserItemStack::new(311, 1)); // Diamond chestplate
        inv.set_item(7, GeyserItemStack::new(312, 1)); // Diamond leggings
        inv.set_item(8, GeyserItemStack::new(313, 1)); // Diamond boots

        let armor = inv.armor();
        assert_eq!(armor[0].java_id(), 310);
        assert_eq!(armor[1].java_id(), 311);
        assert_eq!(armor[2].java_id(), 312);
        assert_eq!(armor[3].java_id(), 313);
    }

    #[test]
    fn test_slot_conversion() {
        let inv = PlayerInventory::new();

        // Crafting output
        let slot = inv.java_slot_to_bedrock(0);
        assert_eq!(slot.container, ContainerSlotType::CraftingOutput);

        // Hotbar
        let slot = inv.java_slot_to_bedrock(36);
        assert_eq!(slot.container, ContainerSlotType::Hotbar);
        assert_eq!(slot.slot, 0);

        // Main inventory
        let slot = inv.java_slot_to_bedrock(9);
        assert_eq!(slot.container, ContainerSlotType::Inventory);
        assert_eq!(slot.slot, 0);
    }
}
