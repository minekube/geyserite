//! Cartography table inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/CartographyInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/CartographyInventoryTranslator.java
//!
//! Handles cartography table inventory with 2 input slots and 1 output slot.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;

use super::base::{BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData};

/// Translator for cartography table inventories
pub struct CartographyInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl CartographyInventoryTranslator {
    /// Create a new cartography translator
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(3), // 2 inputs + 1 output
        }
    }
}

impl Default for CartographyInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for CartographyInventoryTranslator {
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
            BedrockContainerType::Cartography,
            pos.0,
            pos.1,
            pos.2,
        );

        session.send_packet(&packet);
        inventory.set_displayed(true);
        tracing::debug!(
            "Opened cartography inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, _: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Cartography table doesn't send close packet - session and force unused.
        inventory.set_displayed(false);
    }

    fn update_property(
        &self,
        session: &GeyserSession,
        inventory: &mut Inventory,
        key: i32,
        value: i32,
    ) {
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
            ContainerSlotType::CartographyInput => 0,
            ContainerSlotType::CartographyAdditional => 1,
            ContainerSlotType::CartographyResult | ContainerSlotType::CreatedOutput => 2,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        match java_slot {
            0 => 12, // Input
            1 => 13, // Additional
            2 => 50, // Result
            _ => self.base.java_slot_to_bedrock(java_slot),
        }
    }

    fn java_slot_to_bedrock_container(
        &self,
        java_slot: i32,
        inventory: &Inventory,
    ) -> BedrockContainerSlot {
        match java_slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::CartographyInput, 12),
            1 => BedrockContainerSlot::new(ContainerSlotType::CartographyAdditional, 13),
            2 => BedrockContainerSlot::new(ContainerSlotType::CartographyResult, 50),
            _ => self.base.java_slot_to_bedrock_container(java_slot, inventory),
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
        _: &GeyserSession,
        name: String,
        window_id: i32,
        container_type: ContainerType,
    ) -> Inventory {
        // Session unused - inventory creation is purely data-based.
        Inventory::with_title(window_id, self.size(), Some(container_type), name)
    }
}
