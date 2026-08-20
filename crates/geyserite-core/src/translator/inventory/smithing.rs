//! Smithing table inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/SmithingInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/SmithingInventoryTranslator.java
//!
//! Handles smithing table inventory with 3 input slots (template, base, addition) and 1 output slot.
//! This is the 1.20+ version of the smithing table with netherite upgrade templates.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;

use super::base::{BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData};

/// Translator for smithing table inventories (1.20+ with templates)
pub struct SmithingInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl SmithingInventoryTranslator {
    /// Create a new smithing translator
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(4), // 3 inputs + 1 output
        }
    }
}

impl Default for SmithingInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for SmithingInventoryTranslator {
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
            BedrockContainerType::SmithingTable,
            pos.0,
            pos.1,
            pos.2,
        );

        session.send_packet(&packet);
        inventory.set_displayed(true);
        tracing::debug!(
            "Opened smithing inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Force parameter unused - smithing table always sends close packet.
        use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerType as BedrockContainerType};

        let packet = ContainerClosePacket::server_close_with_type(
            inventory.bedrock_id() as i8,
            BedrockContainerType::SmithingTable,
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
            ContainerSlotType::SmithingTableTemplate => 0,
            ContainerSlotType::SmithingTableInput => 1,
            ContainerSlotType::SmithingTableMaterial => 2,
            ContainerSlotType::SmithingTableResult | ContainerSlotType::CreatedOutput => 3,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    // Ported from: `SmithingInventoryTranslator.javaSlotToBedrock` - note these are NOT the
    // player-facing container-relative numbers (1/2/3) previously here; Java's
    // `javaSlotToBedrock` returns the raw Bedrock UI-container slot number (used e.g. by
    // `JavaContainerSetSlotTranslator.updateSmithingTableOutput` to build an `InventorySlotPacket`
    // targeting `ContainerId.UI` directly), which for the smithing table happens to match the
    // same numbers `javaSlotToBedrockContainer` uses for its `BedrockContainerSlot.slot` field.
    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        match java_slot {
            0 => 53, // Template
            1 => 51, // Input/Base
            2 => 52, // Material/Addition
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
            0 => BedrockContainerSlot::new(ContainerSlotType::SmithingTableTemplate, 53),
            1 => BedrockContainerSlot::new(ContainerSlotType::SmithingTableInput, 51),
            2 => BedrockContainerSlot::new(ContainerSlotType::SmithingTableMaterial, 52),
            3 => BedrockContainerSlot::new(ContainerSlotType::SmithingTableResult, 50),
            _ => self.base.java_slot_to_bedrock_container(java_slot, inventory),
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        match java_slot {
            3 => SlotType::Output,
            _ => SlotType::Normal,
        }
    }

    /// Matches Java's `holder.translator() instanceof SmithingInventoryTranslator` check in
    /// `JavaContainerSetSlotTranslator`.
    fn is_smithing(&self) -> bool {
        true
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
