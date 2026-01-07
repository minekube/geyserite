//! Base inventory translator trait and implementations
//!
//! Ported from: org/geysermc/geyser/translator/inventory/InventoryTranslator.java
//!              org/geysermc/geyser/translator/inventory/BaseInventoryTranslator.java
//!              org/geysermc/geyser/translator/inventory/AbstractBlockInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory

use std::collections::HashMap;
use std::sync::Arc;

use crate::inventory::{
    BedrockContainerSlot, Container, ContainerSlotType, ContainerType, GeyserItemStack,
    Inventory, PlayerInventory, SlotType,
};
use crate::session::GeyserSession;

/// Player inventory size constant
pub const PLAYER_INVENTORY_SIZE: usize = 36;
/// Player inventory offset (main inventory starts at Java slot 9)
pub const PLAYER_INVENTORY_OFFSET: usize = 9;

/// Slot info data from Bedrock item stack requests
#[derive(Debug, Clone)]
pub struct ItemStackRequestSlotData {
    /// Container type
    pub container: ContainerSlotType,
    /// Slot number within the container
    pub slot: i32,
    /// Network stack ID
    pub stack_network_id: i32,
}

/// Trait for inventory translators
///
/// Inventory translators handle the conversion between Java and Bedrock
/// inventory formats, including slot mapping and item translation.
pub trait InventoryTranslator: Send + Sync {
    /// Get the size of this inventory (container slots only, excluding player inventory)
    fn size(&self) -> usize;

    /// Get the grid size for crafting (-1 if not a crafting inventory)
    fn grid_size(&self) -> i32 {
        -1
    }

    /// Whether the inventory requires a delay before opening
    fn requires_opening_delay(&self, session: &GeyserSession, inventory: &Inventory) -> bool {
        false
    }

    /// Whether a new inventory can reuse the previous one
    fn can_reuse_inventory(
        &self,
        session: &GeyserSession,
        inventory: &Inventory,
        previous: &Inventory,
    ) -> bool {
        if inventory.container_type() != previous.container_type()
            || inventory.title() != previous.title()
            || inventory.size() != previous.size()
        {
            return false;
        }

        // Ensure previous inventory was initialized
        previous.holder_id() != -1 || previous.holder_position() != (0, 0, 0)
    }

    /// Prepare the inventory before opening (e.g., spawn fake block/entity)
    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool;

    /// Open the inventory
    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory);

    /// Close the inventory and clean up
    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, force: bool);

    /// Update a property in the inventory (e.g., furnace progress)
    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32);

    /// Update the entire inventory
    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory);

    /// Update a single slot
    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize);

    /// Convert a Bedrock slot to a Java slot index
    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32;

    /// Convert a Java slot to a Bedrock slot index
    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32;

    /// Convert a Java slot to a full Bedrock container slot
    fn java_slot_to_bedrock_container(&self, java_slot: i32, inventory: &Inventory) -> BedrockContainerSlot;

    /// Get the slot type for a Java slot
    fn get_slot_type(&self, java_slot: i32) -> SlotType;

    /// Create a new inventory for this translator
    fn create_inventory(
        &self,
        session: &GeyserSession,
        name: String,
        window_id: i32,
        container_type: ContainerType,
    ) -> Inventory;

    /// Whether this item placement should be rejected
    fn should_reject_item_place(
        &self,
        _session: &GeyserSession,
        _inventory: &Inventory,
        _source_container: ContainerSlotType,
        _source_slot: i32,
        _dest_container: ContainerSlotType,
        _dest_slot: i32,
    ) -> bool {
        false
    }
}

/// Base inventory translator implementation for simple containers
pub struct BaseInventoryTranslator {
    size: usize,
}

impl BaseInventoryTranslator {
    pub fn new(size: usize) -> Self {
        Self { size }
    }
}

impl InventoryTranslator for BaseInventoryTranslator {
    fn size(&self) -> usize {
        self.size
    }

    fn prepare_inventory(&self, _session: &GeyserSession, _inventory: &mut Inventory) -> bool {
        true
    }

    fn open_inventory(&self, _session: &GeyserSession, _inventory: &mut Inventory) {
        // Default: no-op
    }

    fn close_inventory(&self, _session: &GeyserSession, _inventory: &mut Inventory, _force: bool) {
        // Default: no-op
    }

    fn update_property(&self, _session: &GeyserSession, _inventory: &mut Inventory, _key: i32, _value: i32) {
        // Default: no-op
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        use bedrock_protocol_rs::packet::{InventoryContentPacket, ItemData as BedrockItemData};
        use crate::translator::item::ItemTranslator;

        // Build content list by translating each item
        let mut contents: Vec<BedrockItemData> = Vec::with_capacity(inventory.size());
        for item in inventory.items() {
            let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
            contents.push(bedrock_item.to_item_data());
        }

        // Send inventory content packet
        let packet = InventoryContentPacket::with_contents(
            inventory.bedrock_id() as u32,
            contents,
        );
        session.send_packet(&packet);

        tracing::trace!(
            "Sent inventory content for container {} with {} items",
            inventory.bedrock_id(),
            inventory.size()
        );
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        use bedrock_protocol_rs::packet::{InventorySlotPacket, ItemData as BedrockItemData};
        use crate::translator::item::ItemTranslator;

        // Get the item at the slot
        let item = inventory.get_item(slot);

        // Translate to Bedrock format
        let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);

        // Convert the Java slot to Bedrock slot
        let bedrock_slot = self.java_slot_to_bedrock(slot as i32);

        // Send inventory slot packet
        let packet = InventorySlotPacket::new(
            inventory.bedrock_id() as u32,
            bedrock_slot as u32,
            bedrock_item.to_item_data(),
        );
        session.send_packet(&packet);

        tracing::trace!(
            "Sent slot update for container {} slot {} (bedrock slot {})",
            inventory.bedrock_id(),
            slot,
            bedrock_slot
        );
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        let slotnum = slot_data.slot;
        match slot_data.container {
            ContainerSlotType::HotbarAndInventory
            | ContainerSlotType::Hotbar
            | ContainerSlotType::Inventory => {
                // Hotbar or inventory
                if slotnum >= 9 {
                    slotnum + self.size as i32 - 9
                } else {
                    slotnum + self.size as i32 + 27
                }
            }
            _ => slotnum,
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        if slot >= self.size as i32 {
            let tmp = slot - self.size as i32;
            if tmp < 27 {
                tmp + 9
            } else {
                tmp - 27
            }
        } else {
            slot
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, _inventory: &Inventory) -> BedrockContainerSlot {
        if slot >= self.size as i32 {
            let tmp = slot - self.size as i32;
            if tmp < 27 {
                BedrockContainerSlot::new(ContainerSlotType::Inventory, tmp + 9)
            } else {
                BedrockContainerSlot::new(ContainerSlotType::Hotbar, tmp - 27)
            }
        } else {
            BedrockContainerSlot::new(ContainerSlotType::Container, slot)
        }
    }

    fn get_slot_type(&self, _java_slot: i32) -> SlotType {
        SlotType::Normal
    }

    fn create_inventory(
        &self,
        _session: &GeyserSession,
        name: String,
        window_id: i32,
        container_type: ContainerType,
    ) -> Inventory {
        Inventory::with_title(window_id, self.size, Some(container_type), name)
    }
}

/// Block-based inventory translator for inventories that need a block holder
pub struct BlockInventoryTranslator {
    base: BaseInventoryTranslator,
    /// The block type to use for fake blocks
    holder_block: i32,
    /// Container type to send to Bedrock
    bedrock_container_type: u8,
}

impl BlockInventoryTranslator {
    pub fn new(size: usize, holder_block: i32, bedrock_container_type: u8) -> Self {
        Self {
            base: BaseInventoryTranslator::new(size),
            holder_block,
            bedrock_container_type,
        }
    }
}

impl InventoryTranslator for BlockInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn requires_opening_delay(&self, _session: &GeyserSession, inventory: &Inventory) -> bool {
        // If using a fake block, we need a delay
        inventory.holder_position() == (0, 0, 0)
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        // TODO: Check if there's a real block we can use
        // For now, create a fake block above the player
        // This would set inventory.set_holder_position(...)
        true
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        // TODO: Send ContainerOpenPacket to Bedrock
        inventory.set_displayed(true);
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, force: bool) {
        // TODO: Remove fake block if we created one
        // TODO: Send ContainerClosePacket to Bedrock
        inventory.set_displayed(false);
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        self.base.update_property(session, inventory, key, value);
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        self.base.bedrock_slot_to_java(slot_data)
    }

    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        self.base.java_slot_to_bedrock(java_slot)
    }

    fn java_slot_to_bedrock_container(&self, java_slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        self.base.java_slot_to_bedrock_container(java_slot, inventory)
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        self.base.get_slot_type(java_slot)
    }

    fn create_inventory(
        &self,
        session: &GeyserSession,
        name: String,
        window_id: i32,
        container_type: ContainerType,
    ) -> Inventory {
        self.base.create_inventory(session, name, window_id, container_type)
    }
}

/// Registry of inventory translators
pub struct InventoryTranslatorRegistry {
    translators: HashMap<ContainerType, Arc<dyn InventoryTranslator>>,
    player_inventory_translator: Arc<dyn InventoryTranslator>,
}

impl InventoryTranslatorRegistry {
    pub fn new() -> Self {
        let player_translator = Arc::new(PlayerInventoryTranslatorImpl::new());

        Self {
            translators: HashMap::new(),
            player_inventory_translator: player_translator,
        }
    }

    /// Register a translator for a container type
    pub fn register(&mut self, container_type: ContainerType, translator: Arc<dyn InventoryTranslator>) {
        self.translators.insert(container_type, translator);
    }

    /// Get a translator for a container type (returns player inventory if None)
    pub fn get(&self, container_type: Option<ContainerType>) -> Arc<dyn InventoryTranslator> {
        match container_type {
            Some(ct) => self.translators
                .get(&ct)
                .cloned()
                .unwrap_or_else(|| self.player_inventory_translator.clone()),
            None => self.player_inventory_translator.clone(),
        }
    }

    /// Get the player inventory translator
    pub fn player_inventory(&self) -> Arc<dyn InventoryTranslator> {
        self.player_inventory_translator.clone()
    }
}

impl Default for InventoryTranslatorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Player inventory translator implementation (placeholder)
struct PlayerInventoryTranslatorImpl {
    size: usize,
}

impl PlayerInventoryTranslatorImpl {
    fn new() -> Self {
        Self { size: 46 }
    }
}

impl InventoryTranslator for PlayerInventoryTranslatorImpl {
    fn size(&self) -> usize {
        self.size
    }

    fn grid_size(&self) -> i32 {
        4 // 2x2 crafting grid
    }

    fn prepare_inventory(&self, _session: &GeyserSession, _inventory: &mut Inventory) -> bool {
        true
    }

    fn open_inventory(&self, _session: &GeyserSession, _inventory: &mut Inventory) {
        // Player inventory is always open
    }

    fn close_inventory(&self, _session: &GeyserSession, _inventory: &mut Inventory, _force: bool) {
        // Player inventory never closes
    }

    fn update_property(&self, _session: &GeyserSession, _inventory: &mut Inventory, _key: i32, _value: i32) {
        // Player inventory has no properties
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        use bedrock_protocol_rs::packet::{InventoryContentPacket, ItemData as BedrockItemData};
        use crate::translator::item::ItemTranslator;

        // For player inventory, we need to send different container IDs for different parts
        // Container 0 = Hotbar + Main inventory (36 slots)
        // Container 120 = Armor (4 slots)
        // Container 119 = Offhand (1 slot)

        // First send the main inventory (hotbar + main inventory)
        // Player inventory layout in Java: slots 0=output, 1-4=crafting, 5-8=armor, 9-44=main+hotbar, 45=offhand
        // We send slots 9-44 as container 0
        let mut main_contents: Vec<BedrockItemData> = Vec::with_capacity(36);
        for i in 9..45 {
            let item = inventory.get_item(i);
            let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
            main_contents.push(bedrock_item.to_item_data());
        }

        let main_packet = InventoryContentPacket::with_contents(0, main_contents);
        session.send_packet(&main_packet);

        // Send armor (container 120, slots 5-8)
        let mut armor_contents: Vec<BedrockItemData> = Vec::with_capacity(4);
        for i in 5..9 {
            let item = inventory.get_item(i);
            let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
            armor_contents.push(bedrock_item.to_item_data());
        }

        let armor_packet = InventoryContentPacket::with_contents(120, armor_contents);
        session.send_packet(&armor_packet);

        // Send offhand (container 119)
        let offhand_item = inventory.get_item(45);
        let offhand_bedrock = ItemTranslator::translate_to_bedrock(session, offhand_item);
        let offhand_packet = InventoryContentPacket::with_contents(119, vec![offhand_bedrock.to_item_data()]);
        session.send_packet(&offhand_packet);

        tracing::trace!("Sent full player inventory update");
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        use bedrock_protocol_rs::packet::{InventorySlotPacket, ItemData as BedrockItemData};
        use crate::translator::item::ItemTranslator;

        let item = inventory.get_item(slot);
        let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
        let bedrock_item_data = bedrock_item.to_item_data();

        // Determine container ID and bedrock slot based on Java slot
        let (container_id, bedrock_slot) = match slot {
            // Armor slots (Java 5-8 -> Bedrock container 120, slots 0-3)
            5..=8 => (120u32, (slot - 5) as u32),
            // Main inventory + hotbar (Java 9-44 -> Bedrock container 0, slots 0-35)
            9..=44 => (0u32, (slot - 9) as u32),
            // Offhand (Java 45 -> Bedrock container 119, slot 0)
            45 => (119u32, 0u32),
            // Crafting output/input (Java 0-4 -> container 0 for now)
            _ => (0u32, slot as u32),
        };

        let packet = InventorySlotPacket::new(container_id, bedrock_slot, bedrock_item_data);
        session.send_packet(&packet);

        tracing::trace!(
            "Sent player inventory slot update: Java slot {} -> Bedrock container {} slot {}",
            slot,
            container_id,
            bedrock_slot
        );
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        let slot = slot_data.slot;
        match slot_data.container {
            ContainerSlotType::CraftingOutput => 0,
            ContainerSlotType::CraftingInput => slot + 1,
            ContainerSlotType::Armor => slot + 5,
            ContainerSlotType::Inventory => slot + 9,
            ContainerSlotType::Hotbar => slot + 36,
            ContainerSlotType::Offhand => 45,
            _ => slot,
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        match slot {
            0 => 0, // Crafting output
            1..=4 => slot - 1, // Crafting input
            5..=8 => slot - 5, // Armor
            9..=35 => slot - 9, // Main inventory
            36..=44 => slot - 36, // Hotbar
            45 => 0, // Offhand
            _ => slot,
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, _inventory: &Inventory) -> BedrockContainerSlot {
        match slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::CraftingOutput, 0),
            1..=4 => BedrockContainerSlot::new(ContainerSlotType::CraftingInput, slot - 1),
            5..=8 => BedrockContainerSlot::new(ContainerSlotType::Armor, slot - 5),
            9..=35 => BedrockContainerSlot::new(ContainerSlotType::Inventory, slot - 9),
            36..=44 => BedrockContainerSlot::new(ContainerSlotType::Hotbar, slot - 36),
            45 => BedrockContainerSlot::new(ContainerSlotType::Offhand, 0),
            _ => BedrockContainerSlot::new(ContainerSlotType::Container, slot),
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        match java_slot {
            0 => SlotType::Output,
            1..=4 => SlotType::CraftingGrid,
            _ => SlotType::Normal,
        }
    }

    fn create_inventory(
        &self,
        _session: &GeyserSession,
        _name: String,
        _window_id: i32,
        _container_type: ContainerType,
    ) -> Inventory {
        // Player inventory is special - this shouldn't be called normally
        Inventory::new(0, self.size, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base_translator_slot_conversion() {
        let translator = BaseInventoryTranslator::new(27); // Chest size

        // Container slot (0-26 in Java -> 0-26 in Bedrock)
        assert_eq!(translator.java_slot_to_bedrock(0), 0);
        assert_eq!(translator.java_slot_to_bedrock(26), 26);

        // Player main inventory (27-53 in Java -> 9-35 in Bedrock)
        // Formula: slot - size -> if tmp < 27: tmp + 9
        assert_eq!(translator.java_slot_to_bedrock(27), 9);  // 27-27=0, 0+9=9
        assert_eq!(translator.java_slot_to_bedrock(53), 35); // 53-27=26, 26+9=35

        // Player hotbar (54-62 in Java -> 0-8 in Bedrock)
        // Formula: slot - size -> if tmp >= 27: tmp - 27
        assert_eq!(translator.java_slot_to_bedrock(54), 0);  // 54-27=27, 27-27=0
        assert_eq!(translator.java_slot_to_bedrock(62), 8);  // 62-27=35, 35-27=8
    }

    #[test]
    fn test_player_translator_slot_conversion() {
        let translator = PlayerInventoryTranslatorImpl::new();

        // Crafting output
        assert_eq!(translator.java_slot_to_bedrock(0), 0);

        // Crafting grid
        assert_eq!(translator.java_slot_to_bedrock(1), 0);
        assert_eq!(translator.java_slot_to_bedrock(4), 3);

        // Armor
        assert_eq!(translator.java_slot_to_bedrock(5), 0);
        assert_eq!(translator.java_slot_to_bedrock(8), 3);

        // Hotbar
        assert_eq!(translator.java_slot_to_bedrock(36), 0);
        assert_eq!(translator.java_slot_to_bedrock(44), 8);
    }

    #[test]
    fn test_slot_types() {
        let translator = PlayerInventoryTranslatorImpl::new();

        assert_eq!(translator.get_slot_type(0), SlotType::Output);
        assert_eq!(translator.get_slot_type(1), SlotType::CraftingGrid);
        assert_eq!(translator.get_slot_type(4), SlotType::CraftingGrid);
        assert_eq!(translator.get_slot_type(5), SlotType::Normal); // Armor
        assert_eq!(translator.get_slot_type(36), SlotType::Normal); // Hotbar
    }

    #[test]
    fn test_registry() {
        let mut registry = InventoryTranslatorRegistry::new();

        // Register a chest translator
        let chest_translator = Arc::new(BaseInventoryTranslator::new(27));
        registry.register(ContainerType::Generic9x3, chest_translator);

        // Get registered translator
        let translator = registry.get(Some(ContainerType::Generic9x3));
        assert_eq!(translator.size(), 27);

        // Get player inventory for None
        let player = registry.get(None);
        assert_eq!(player.size(), 46);
    }
}
