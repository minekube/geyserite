//! Anvil inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/AnvilInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/AnvilInventoryTranslator.java
//!
//! Handles the 3-slot anvil inventory:
//! - Slot 0: Input (item to repair/rename)
//! - Slot 1: Material (repair material or second item for combining)
//! - Slot 2: Output (result)

use crate::inventory::updater::anvil_inventory_updater;
use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};
use crate::translator::item::ItemTranslator;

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

    /// Sends a Java slot's item as-is, without repair-cost hijacking.
    fn send_plain_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        use bedrock_protocol_rs::packet::InventorySlotPacket;

        let item = inventory.get_item(slot);
        let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
        let packet = InventorySlotPacket::new(
            inventory.bedrock_id() as u32,
            self.java_slot_to_bedrock(slot as i32) as u32,
            bedrock_item.to_item_data(),
        );
        session.send_packet(&packet);
    }

    /// Sends the anvil's target slot with its repair cost hijacked to correct the displayed
    /// level cost, unless doing so would reset Bedrock's in-progress rename text.
    ///
    /// Ported from: `AnvilInventoryUpdater.updateTargetSlot(InventoryTranslator, GeyserSession, AnvilContainer, int)`.
    fn update_target_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: i32) {
        use bedrock_protocol_rs::packet::InventorySlotPacket;

        let item = inventory.get_item(slot as usize);
        let bedrock_item = ItemTranslator::translate_to_bedrock(session, item);
        let item_data = anvil_inventory_updater::hijack_repair_cost(session, inventory, bedrock_item.to_item_data());

        if slot == 0 && anvil_inventory_updater::is_renaming(session, inventory, true) {
            // Can't change the RepairCost because it resets the name field on Bedrock.
            return;
        }

        inventory.set_anvil_last_target_slot(slot);

        let packet = InventorySlotPacket::new(
            inventory.bedrock_id() as u32,
            self.java_slot_to_bedrock(slot) as u32,
            item_data,
        );
        session.send_packet(&packet);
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
        // The only property sent by Java is key 0, the level cost.
        if key != 0 {
            return;
        }

        inventory.set_anvil_java_level_cost(value);
        inventory.set_anvil_use_java_level_cost(true);

        self.update_slot(session, inventory, 1);
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        anvil_inventory_updater::update_inventory_state(session, inventory);
        let target_slot = anvil_inventory_updater::get_target_slot(session, inventory);

        for i in 0..self.size() {
            let bedrock_slot = self.java_slot_to_bedrock(i as i32);
            if bedrock_slot == 50 {
                continue;
            }
            if i as i32 == target_slot {
                self.update_target_slot(session, inventory, target_slot);
            } else {
                self.send_plain_slot(session, inventory, i);
            }
        }
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        anvil_inventory_updater::update_inventory_state(session, inventory);

        let last_target_slot = inventory.anvil_last_target_slot();
        let target_slot = anvil_inventory_updater::get_target_slot(session, inventory);
        let java_slot = slot as i32;

        if target_slot != java_slot {
            // Update the requested slot.
            self.send_plain_slot(session, inventory, slot);
        } else if last_target_slot != java_slot {
            // Update the previous target slot to remove repair cost changes.
            self.send_plain_slot(session, inventory, last_target_slot as usize);
        }

        self.update_target_slot(session, inventory, target_slot);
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
