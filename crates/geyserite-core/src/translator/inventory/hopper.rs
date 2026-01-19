//! Hopper inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/HopperInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/HopperInventoryTranslator.java
//!
//! Handles the 5-slot hopper inventory.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Hopper inventory translator
///
/// Hoppers have 5 slots in a row.
/// Uses ContainerSlotType::LEVEL_ENTITY for Bedrock slot mapping.
pub struct HopperInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl HopperInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(5),
        }
    }
}

impl Default for HopperInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for HopperInventoryTranslator {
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
            BedrockContainerType::Hopper,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened hopper inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, force: bool) {
        use bedrock_protocol_rs::packet::ContainerClosePacket;

        if force || inventory.is_displayed() {
            let packet = ContainerClosePacket::server_close(inventory.bedrock_id() as i8);
            session.send_packet(&packet);
        }

        inventory.set_displayed(false);
        tracing::debug!("Closed hopper inventory {}", inventory.bedrock_id());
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

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        self.base.java_slot_to_bedrock(slot)
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        if slot < self.size() as i32 {
            BedrockContainerSlot::new(ContainerSlotType::LevelEntity, slot)
        } else {
            self.base.java_slot_to_bedrock_container(slot, inventory)
        }
    }

    fn get_slot_type(&self, _: i32) -> SlotType {
        // All hopper slots are normal type - slot number unused.
        SlotType::Normal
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
