//! Crafting table inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/CraftingInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/CraftingInventoryTranslator.java
//!
//! Handles the 3x3 crafting grid inventory found in crafting tables.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Crafting table inventory translator
///
/// Java crafting table layout:
/// - Slot 0: Output
/// - Slots 1-9: 3x3 crafting grid
///
/// Bedrock uses ContainerSlotType::CRAFTING_INPUT with slots 32-40
/// and ContainerSlotType::CRAFTING_OUTPUT/CREATED_OUTPUT for output
pub struct CraftingInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl CraftingInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(10),
        }
    }

    /// Check if a slot is part of the crafting grid (slots 1-9)
    pub fn is_crafting_grid(slot: i32) -> bool {
        slot >= 1 && slot <= 9
    }
}

impl Default for CraftingInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for CraftingInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn grid_size(&self) -> i32 {
        9 // 3x3 crafting grid
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        // Note: Java Geyser uses BlockInventoryHolder.prepareInventory() which:
        // 1. canUseRealBlock() - checks if player clicked a valid crafting table block
        // 2. If not, findAvailableWorldSpace() places a fake block in the world
        // 3. setCustomName() if the container has a custom title
        // This allows opening crafting tables from commands without a real block.
        // Requires: WorldManager, BlockMappings, fake block placement/cleanup.
        // See: BlockInventoryHolder.prepareInventory() in Java Geyser.
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::{ContainerOpenPacket, ContainerType as BedrockContainerType};

        // Get the holder position
        let pos = inventory.holder_position();

        // Send ContainerOpenPacket to Bedrock
        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            BedrockContainerType::Workbench,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened crafting inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, _session: &GeyserSession, inventory: &mut Inventory, _force: bool) {
        // Crafting table doesn't send ContainerClosePacket
        // Just clean up the inventory state
        inventory.set_displayed(false);
        tracing::debug!("Closed crafting inventory {}", inventory.bedrock_id());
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
        match slot_data.container {
            ContainerSlotType::CraftingInput => {
                // Java goes from 1-9, left to right then up to down
                // Bedrock is the same, but starts from 32
                slot_data.slot - 31
            }
            ContainerSlotType::CraftingOutput | ContainerSlotType::CreatedOutput => 0,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        if slot < self.size() as i32 {
            if slot == 0 {
                50 // Output slot
            } else {
                slot + 31 // Input grid (1-9 -> 32-40)
            }
        } else {
            self.base.java_slot_to_bedrock(slot)
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        if Self::is_crafting_grid(slot) {
            BedrockContainerSlot::new(ContainerSlotType::CraftingInput, slot + 31)
        } else if slot == 0 {
            BedrockContainerSlot::new(ContainerSlotType::CraftingOutput, 0)
        } else {
            self.base.java_slot_to_bedrock_container(slot, inventory)
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        if java_slot == 0 {
            SlotType::Output
        } else {
            SlotType::Normal
        }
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
