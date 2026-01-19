//! Generic 3x3 inventory translator for droppers and dispensers
//!
//! Ported from: org/geysermc/geyser/translator/inventory/Generic3X3InventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/Generic3X3InventoryTranslator.java
//!
//! Handles dispenser and dropper inventories with 9 slots in a 3x3 grid.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;

use super::base::{BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData};

/// Translator for generic 3x3 inventories (dispensers and droppers)
pub struct Generic3x3InventoryTranslator {
    base: BaseInventoryTranslator,
}

impl Generic3x3InventoryTranslator {
    /// Create a new generic 3x3 translator
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(9),
        }
    }
}

impl Default for Generic3x3InventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for Generic3x3InventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::{ContainerOpenPacket, ContainerType as BedrockContainerType};

        let pos = inventory.holder_position();

        // Check if this is a dropper or dispenser based on the container type
        // Default to dispenser
        let container_type = BedrockContainerType::Dispenser;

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
            "Opened generic 3x3 inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Force parameter unused - dispenser/dropper always sends close packet.
        use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerType as BedrockContainerType};

        let packet = ContainerClosePacket::server_close_with_type(
            inventory.bedrock_id() as i8,
            BedrockContainerType::Dispenser,
        );
        session.send_packet(&packet);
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
            ContainerSlotType::LevelEntity => slot_data.slot,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        if java_slot < 9 {
            java_slot
        } else {
            self.base.java_slot_to_bedrock(java_slot)
        }
    }

    fn java_slot_to_bedrock_container(
        &self,
        java_slot: i32,
        inventory: &Inventory,
    ) -> BedrockContainerSlot {
        if java_slot < 9 {
            BedrockContainerSlot::new(ContainerSlotType::LevelEntity, java_slot)
        } else {
            self.base.java_slot_to_bedrock_container(java_slot, inventory)
        }
    }

    fn get_slot_type(&self, _: i32) -> SlotType {
        // All 3x3 container slots are normal type - slot number unused.
        SlotType::Normal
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
