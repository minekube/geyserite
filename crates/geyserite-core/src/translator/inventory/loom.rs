//! Loom inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/LoomInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/LoomInventoryTranslator.java
//!
//! Handles loom inventory with 3 input slots (banner, dye, pattern) and 1 output slot.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;

use super::base::{BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData};

/// Translator for loom inventories
pub struct LoomInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl LoomInventoryTranslator {
    /// Create a new loom translator
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(4), // 3 inputs + 1 output
        }
    }
}

impl Default for LoomInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for LoomInventoryTranslator {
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
            BedrockContainerType::Loom,
            pos.0,
            pos.1,
            pos.2,
        );

        session.send_packet(&packet);
        inventory.set_displayed(true);
        tracing::debug!(
            "Opened loom inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Force parameter unused - loom always sends close packet.
        use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerType as BedrockContainerType};

        let packet = ContainerClosePacket::server_close_with_type(
            inventory.bedrock_id() as i8,
            BedrockContainerType::Loom,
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
            ContainerSlotType::LoomInput => 0,
            ContainerSlotType::LoomDye => 1,
            ContainerSlotType::LoomMaterial => 2,
            ContainerSlotType::LoomResult | ContainerSlotType::CreatedOutput => 3,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        match java_slot {
            0 => 9,  // Banner input
            1 => 10, // Dye
            2 => 11, // Pattern
            3 => 50, // Result
            _ => self.base.java_slot_to_bedrock(java_slot),
        }
    }

    fn java_slot_to_bedrock_container(
        &self,
        java_slot: i32,
        inventory: &Inventory,
    ) -> BedrockContainerSlot {
        match java_slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::LoomInput, 9),
            1 => BedrockContainerSlot::new(ContainerSlotType::LoomDye, 10),
            2 => BedrockContainerSlot::new(ContainerSlotType::LoomMaterial, 11),
            3 => BedrockContainerSlot::new(ContainerSlotType::LoomResult, 50),
            _ => self.base.java_slot_to_bedrock_container(java_slot, inventory),
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        match java_slot {
            3 => SlotType::Output,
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
