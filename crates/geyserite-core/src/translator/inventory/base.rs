//! Base inventory translator trait and implementations
//!
//! Ported from: org/geysermc/geyser/translator/inventory/InventoryTranslator.java
//!              org/geysermc/geyser/translator/inventory/BaseInventoryTranslator.java
//!              org/geysermc/geyser/translator/inventory/AbstractBlockInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory

use std::collections::HashMap;
use std::sync::Arc;

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType,
    Inventory, SlotType,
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
    ///
    /// Default implementation returns false - parameters intentionally unused in base trait.
    /// Override in specific translators that need session/inventory context.
    fn requires_opening_delay(&self, _: &GeyserSession, _: &Inventory) -> bool {
        false
    }

    /// Whether a new inventory can reuse the previous one
    fn can_reuse_inventory(
        &self,
        _session: &GeyserSession,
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

    /// Whether this is the smithing-table translator (1.20+ template smithing).
    ///
    /// Ported from Java's `holder.translator() instanceof SmithingInventoryTranslator` check in
    /// `JavaContainerSetSlotTranslator.translate`. Rust trait objects (`Arc<dyn
    /// InventoryTranslator>`) can't be downcast to a concrete type by identity the way Java's
    /// `instanceof` can without extra machinery (`Any` + explicit `as_any()` plumbing on every
    /// implementor), so this is a small marker method overridden by `SmithingInventoryTranslator`
    /// instead - functionally equivalent for this one check.
    fn is_smithing(&self) -> bool {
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

    /// Matches Java: simple containers that don't need a fake block/entity spawned
    /// (no `BaseInventoryTranslator.java` subclass overrides this away from the
    /// common pattern of returning true - no preparation needed, proceed).
    fn prepare_inventory(&self, _session: &GeyserSession, _inventory: &mut Inventory) -> bool {
        true
    }

    fn open_inventory(&self, _: &GeyserSession, _: &mut Inventory) {
        // No-op: BaseInventoryTranslator doesn't send open packets.
        // Specific translators override this with actual implementation.
    }

    fn close_inventory(&self, _: &GeyserSession, _: &mut Inventory, _: bool) {
        // No-op: BaseInventoryTranslator doesn't send close packets.
        // Specific translators override this with actual implementation.
    }

    fn update_property(&self, _: &GeyserSession, _: &mut Inventory, _: i32, _: i32) {
        // No-op: BaseInventoryTranslator doesn't handle properties.
        // Specific translators override this with actual implementation.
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
        use bedrock_protocol_rs::packet::InventorySlotPacket;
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

    fn java_slot_to_bedrock_container(&self, slot: i32, _: &Inventory) -> BedrockContainerSlot {
        // Inventory parameter unused - container slot mapping depends only on
        // the java slot number and translator's size, not inventory state.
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

    fn get_slot_type(&self, _: i32) -> SlotType {
        // All slots in base containers are normal type - slot number doesn't matter.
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
    /// The Bedrock block runtime ID to use for fake blocks
    holder_block_runtime_id: u32,
    /// Container type to send to Bedrock
    bedrock_container_type: u8,
}

impl BlockInventoryTranslator {
    pub fn new(size: usize, holder_block_runtime_id: u32, bedrock_container_type: u8) -> Self {
        Self {
            base: BaseInventoryTranslator::new(size),
            holder_block_runtime_id,
            bedrock_container_type,
        }
    }

    /// Find an available world space for a fake block
    ///
    /// Tries to place above the player first, then below.
    /// Returns None if no suitable position is found.
    fn find_available_world_space(&self, session: &GeyserSession) -> Option<(i32, i32, i32)> {
        let player_pos = session.player_entity().base().position();
        let player_x = player_pos.x as i32;
        let player_y = player_pos.y as i32;
        let player_z = player_pos.z as i32;

        // Get dimension bounds
        let dimension = session.bedrock_dimension();
        let (min_y, max_y) = match dimension {
            0 => (0, 255),           // Overworld (old)
            1 => (0, 127),           // Nether
            2 => (0, 255),           // End
            _ => (-64, 319),         // Modern overworld with extended height
        };

        // Try above player first
        let above_y = player_y + 3;
        if above_y >= min_y && above_y < max_y {
            if self.can_use_world_space(session, player_x, above_y, player_z) {
                return Some((player_x, above_y, player_z));
            }
        }

        // Try below player
        let below_y = player_y - 4;
        if below_y >= min_y && below_y < max_y {
            if self.can_use_world_space(session, player_x, below_y, player_z) {
                return Some((player_x, below_y, player_z));
            }
        }

        None
    }

    /// Check if a position can be used for a fake block
    ///
    /// Avoids positions with block entities since they need complex restoration.
    fn can_use_world_space(&self, session: &GeyserSession, x: i32, y: i32, z: i32) -> bool {
        let chunk_cache = session.chunk_cache().read();
        let block_state = chunk_cache.get_block_at(x, y, z);
        // Simple check - if block state is 0 (air) it's safe
        // More complex checks would verify it's not a block entity
        block_state == 0
    }

    /// Send a fake block to the client at the given position
    fn send_fake_block(&self, session: &GeyserSession, pos: (i32, i32, i32)) {
        use bedrock_protocol_rs::packet::UpdateBlockPacket;

        let packet = UpdateBlockPacket::with_flag_all_priority(
            pos.0,
            pos.1,
            pos.2,
            self.holder_block_runtime_id,
        );
        session.send_packet(&packet);
    }

    /// Send custom name for the fake block
    fn send_block_custom_name(&self, session: &GeyserSession, pos: (i32, i32, i32), title: &str) {
        use bedrock_protocol_rs::packet::{BlockEntityDataPacket, BlockPosition};
        use std::collections::HashMap;

        let mut nbt_data: HashMap<String, nbtx::Value> = HashMap::new();
        nbt_data.insert("x".to_string(), nbtx::Value::Int(pos.0));
        nbt_data.insert("y".to_string(), nbtx::Value::Int(pos.1));
        nbt_data.insert("z".to_string(), nbtx::Value::Int(pos.2));
        nbt_data.insert("CustomName".to_string(), nbtx::Value::String(title.to_string()));

        let compound = nbtx::Value::Compound(nbt_data);
        let nbt_bytes = match nbtx::to_net_bytes(&compound) {
            Ok(bytes) => bytes,
            Err(e) => {
                tracing::error!("Failed to serialize block entity NBT: {}", e);
                return;
            }
        };

        let packet = BlockEntityDataPacket {
            block_position: BlockPosition::new(pos.0, pos.1 as u32, pos.2),
            data: nbt_bytes,
        };
        session.send_packet(&packet);
    }

    /// Reset a fake block back to air (or the real block)
    fn reset_block(&self, session: &GeyserSession, pos: (i32, i32, i32)) {
        use bedrock_protocol_rs::packet::UpdateBlockPacket;

        // Get the real block from chunk cache
        let real_block = {
            let chunk_cache = session.chunk_cache().read();
            chunk_cache.get_block_at(pos.0, pos.1, pos.2)
        };

        // Convert Java block state to Bedrock runtime ID using block registry
        let bedrock_runtime_id: u32 = if real_block == 0 {
            0 // Air
        } else {
            // Use block registry to get the Bedrock runtime ID
            crate::registry::BlockRegistries::get_default_mappings()
                .map(|mappings| {
                    mappings.get_by_java_id(real_block)
                        .map(|m| m.bedrock_runtime_id as u32)
                        .unwrap_or(0)
                })
                .unwrap_or(0) // Fallback to air if mapping not found
        };

        let packet = UpdateBlockPacket::with_flag_all_priority(
            pos.0,
            pos.1,
            pos.2,
            bedrock_runtime_id,
        );
        session.send_packet(&packet);
    }
}

impl InventoryTranslator for BlockInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn requires_opening_delay(&self, _: &GeyserSession, inventory: &Inventory) -> bool {
        // Session unused - delay decision based purely on inventory state.
        // If using a fake block (no holder position yet), we need a delay.
        inventory.holder_position() == (0, 0, 0)
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        // Find an available world space for the fake block
        let position = match self.find_available_world_space(session) {
            Some(pos) => pos,
            None => {
                tracing::warn!("Could not find available world space for inventory");
                return false;
            }
        };

        // Send the fake block to the client
        self.send_fake_block(session, position);

        // Set the custom name for the block
        self.send_block_custom_name(session, position, inventory.title());

        // Store the position in the inventory
        inventory.set_holder_position(position);
        inventory.set_using_real_block(false);

        log_fake_block_inventory(position, inventory.title().len());

        true
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::{ContainerOpenPacket, ContainerType as BedrockContainerType};

        // Get the holder position
        let pos = inventory.holder_position();

        // Convert bedrock container type
        let container_type = BedrockContainerType::from_id(self.bedrock_container_type as i8)
            .unwrap_or(BedrockContainerType::Container);

        // Send ContainerOpenPacket to Bedrock
        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            container_type,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened block inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, force: bool) {
        use bedrock_protocol_rs::packet::ContainerClosePacket;

        // Send ContainerClosePacket to Bedrock
        if force || inventory.is_displayed() {
            let packet = ContainerClosePacket::server_close(inventory.bedrock_id() as i8);
            session.send_packet(&packet);
        }

        // Reset the fake block back to the real block
        if !inventory.is_using_real_block() {
            let pos = inventory.holder_position();
            if pos != (0, 0, 0) {
                self.reset_block(session, pos);
                tracing::debug!("Reset fake block at {:?}", pos);
            }
        }

        inventory.set_displayed(false);
        tracing::debug!("Closed block inventory {}", inventory.bedrock_id());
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

pub(crate) fn log_fake_block_inventory(position: (i32, i32, i32), title_len: usize) {
    tracing::debug!("Prepared fake block inventory at {position:?} (title_len={title_len})");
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

/// Player inventory translator implementation
///
/// Handles the player's personal inventory which has a unique layout:
/// - Slot 0: Crafting output
/// - Slots 1-4: 2x2 crafting grid
/// - Slots 5-8: Armor slots
/// - Slots 9-35: Main inventory
/// - Slots 36-44: Hotbar
/// - Slot 45: Offhand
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

    /// Matches Java: `PlayerInventoryTranslator.prepareInventory()` returns true
    /// unconditionally - the player's own inventory needs no fake block/entity setup.
    fn prepare_inventory(&self, _session: &GeyserSession, _inventory: &mut Inventory) -> bool {
        true
    }

    fn open_inventory(&self, _: &GeyserSession, _: &mut Inventory) {
        // Player inventory is always open - no packet sent, all parameters unused.
    }

    fn close_inventory(&self, _: &GeyserSession, _: &mut Inventory, _: bool) {
        // Player inventory never closes - no packet sent, all parameters unused.
    }

    fn update_property(&self, _: &GeyserSession, _: &mut Inventory, _: i32, _: i32) {
        // Player inventory has no properties - all parameters unused.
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
        use bedrock_protocol_rs::packet::InventorySlotPacket;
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
            // Crafting output/input (Java 0-4 -> container 0, mapped to slot directly)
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

    fn java_slot_to_bedrock_container(&self, slot: i32, _: &Inventory) -> BedrockContainerSlot {
        // Inventory parameter unused - player inventory slot mapping is fixed.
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
