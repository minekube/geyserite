//! Brewing stand inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/BrewingInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/BrewingInventoryTranslator.java
//!
//! Handles the 5-slot brewing stand inventory:
//! - Slots 0-2: Potion bottles (output)
//! - Slot 3: Ingredient
//! - Slot 4: Blaze powder (fuel)

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Brewing stand inventory translator
///
/// Java slot layout:
/// - Slots 0, 1, 2: Potion bottles (left to right)
/// - Slot 3: Ingredient (top center)
/// - Slot 4: Blaze powder fuel (top left)
///
/// Bedrock slot layout:
/// - Slot 0: Ingredient (BREWING_INPUT)
/// - Slots 1, 2, 3: Potion bottles (BREWING_RESULT)
/// - Slot 4: Fuel (BREWING_FUEL)
pub struct BrewingInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl BrewingInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(5),
        }
    }
}

impl Default for BrewingInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for BrewingInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::{
            ContainerOpenPacket, ContainerSetDataPacket, ContainerType as BedrockContainerType,
        };

        let pos = inventory.holder_position();

        // Open the container
        let open_packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            BedrockContainerType::BrewingStand,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&open_packet);

        // Send initial fuel total (max = 20 uses per blaze powder)
        let fuel_packet = ContainerSetDataPacket::new(
            inventory.bedrock_id() as i8,
            1, // BREWING_STAND_FUEL_TOTAL
            20,
        );
        session.send_packet(&fuel_packet);

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened brewing stand inventory {} at {:?}",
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
        tracing::debug!("Closed brewing stand inventory {}", inventory.bedrock_id());
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        use bedrock_protocol_rs::packet::ContainerSetDataPacket;

        // Java properties:
        // 0 = brew time remaining (0-400 ticks)
        // 1 = fuel amount (0-20 uses)
        let bedrock_property = match key {
            0 => 0, // BREWING_STAND_BREW_TIME
            1 => 2, // BREWING_STAND_FUEL_AMOUNT
            _ => return,
        };

        let packet = ContainerSetDataPacket::new(
            inventory.bedrock_id() as i8,
            bedrock_property,
            value,
        );
        session.send_packet(&packet);

        tracing::trace!("Brewing stand property update: key={}, value={}", key, value);
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        match slot_data.container {
            ContainerSlotType::BrewingInput => 3, // Ingredient
            ContainerSlotType::BrewingResult => {
                // Potion bottles: Bedrock slots 1-3 → Java slots 0-2
                slot_data.slot - 1
            }
            ContainerSlotType::BrewingFuel => 4,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        match slot {
            0 => 1, // Potion bottle 1
            1 => 2, // Potion bottle 2
            2 => 3, // Potion bottle 3
            3 => 0, // Ingredient
            4 => 4, // Fuel
            _ => self.base.java_slot_to_bedrock(slot),
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        match slot {
            0 | 1 | 2 => BedrockContainerSlot::new(
                ContainerSlotType::BrewingResult,
                self.java_slot_to_bedrock(slot),
            ),
            3 => BedrockContainerSlot::new(ContainerSlotType::BrewingInput, 0),
            4 => BedrockContainerSlot::new(ContainerSlotType::BrewingFuel, 4),
            _ => self.base.java_slot_to_bedrock_container(slot, inventory),
        }
    }

    fn get_slot_type(&self, _java_slot: i32) -> SlotType {
        // All slots are normal - potions can be taken from any slot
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
