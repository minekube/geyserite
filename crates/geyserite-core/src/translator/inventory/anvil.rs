//! Anvil inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/AnvilInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/AnvilInventoryTranslator.java
//!
//! Handles the 3-slot anvil inventory:
//! - Slot 0: Input (item to repair/rename)
//! - Slot 1: Material (repair material or second item for combining)
//! - Slot 2: Output (result)

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Anvil inventory translator
///
/// Anvil slot mappings:
/// - Java slot 0 → Bedrock ANVIL_INPUT slot 1
/// - Java slot 1 → Bedrock ANVIL_MATERIAL slot 2
/// - Java slot 2 → Bedrock ANVIL_RESULT slot 50
pub struct AnvilInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl AnvilInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(3),
        }
    }
}

impl Default for AnvilInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for AnvilInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::{ContainerOpenPacket, ContainerType as BedrockContainerType};

        let pos = inventory.holder_position();

        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            BedrockContainerType::Anvil,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened anvil inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, _: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Anvil doesn't send ContainerClosePacket - session and force unused.
        inventory.set_displayed(false);
        tracing::debug!("Closed anvil inventory {}", inventory.bedrock_id());
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        // Property key for anvil level cost
        const PROP_LEVEL_COST: i32 = 100;

        // Key 0 is the level cost
        if key != 0 {
            return;
        }

        // Store the Java level cost in the inventory
        // This affects how the material slot is displayed
        inventory.set_property(PROP_LEVEL_COST, value);

        // Update the material slot to refresh the display
        self.update_slot(session, inventory, 1);

        tracing::trace!("Anvil level cost updated: {}", value);
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        match slot_data.container {
            ContainerSlotType::AnvilInput => 0,
            ContainerSlotType::AnvilMaterial => 1,
            ContainerSlotType::AnvilResult | ContainerSlotType::CreatedOutput => 2,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        match slot {
            0 => 1,  // Input
            1 => 2,  // Material
            2 => 50, // Result
            _ => self.base.java_slot_to_bedrock(slot),
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        match slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::AnvilInput, 1),
            1 => BedrockContainerSlot::new(ContainerSlotType::AnvilMaterial, 2),
            2 => BedrockContainerSlot::new(ContainerSlotType::AnvilResult, 50),
            _ => self.base.java_slot_to_bedrock_container(slot, inventory),
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        match java_slot {
            2 => SlotType::Output,
            _ => SlotType::Normal,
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
