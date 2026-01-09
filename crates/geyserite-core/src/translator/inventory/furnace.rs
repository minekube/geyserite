//! Furnace inventory translators
//!
//! Ported from: org/geysermc/geyser/translator/inventory/furnace/FurnaceInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/furnace
//!
//! Also implements:
//! - org/geysermc/geyser/translator/inventory/furnace/BlastFurnaceInventoryTranslator.java
//! - org/geysermc/geyser/translator/inventory/furnace/SmokerInventoryTranslator.java
//!
//! Handles furnace, blast furnace, and smoker inventories.
//! All three have the same slot layout but different container types.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Furnace inventory translator
///
/// Furnace slot layout:
/// - Slot 0: Input slot (item to smelt)
/// - Slot 1: Fuel slot
/// - Slot 2: Output slot
///
/// Properties:
/// - 0: Fire lit time (burn progress)
/// - 1: Maximum fire time
/// - 2: Progress time
/// - 3: Maximum progress time
///
/// Ported from: org/geysermc/geyser/translator/inventory/furnace/FurnaceInventoryTranslator.java
pub struct FurnaceInventoryTranslator {
    base: BaseInventoryTranslator,
    container_type: bedrock_protocol_rs::packet::ContainerType,
    /// The slot type for the ingredient slot (varies by furnace type)
    ingredient_slot_type: ContainerSlotType,
}

impl FurnaceInventoryTranslator {
    /// Create a standard furnace translator
    ///
    /// Ported from: org/geysermc/geyser/translator/inventory/furnace/FurnaceInventoryTranslator.java
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(3),
            container_type: bedrock_protocol_rs::packet::ContainerType::Furnace,
            ingredient_slot_type: ContainerSlotType::FurnaceIngredient,
        }
    }

    /// Create a blast furnace translator
    ///
    /// Ported from: org/geysermc/geyser/translator/inventory/furnace/BlastFurnaceInventoryTranslator.java
    pub fn blast_furnace() -> Self {
        Self {
            base: BaseInventoryTranslator::new(3),
            container_type: bedrock_protocol_rs::packet::ContainerType::BlastFurnace,
            // BlastFurnaceIngredient maps to FurnaceIngredient in our simplified enum
            ingredient_slot_type: ContainerSlotType::FurnaceIngredient,
        }
    }

    /// Create a smoker translator
    ///
    /// Ported from: org/geysermc/geyser/translator/inventory/furnace/SmokerInventoryTranslator.java
    pub fn smoker() -> Self {
        Self {
            base: BaseInventoryTranslator::new(3),
            container_type: bedrock_protocol_rs::packet::ContainerType::Smoker,
            // SmokerIngredient maps to FurnaceIngredient in our simplified enum
            ingredient_slot_type: ContainerSlotType::FurnaceIngredient,
        }
    }
}

impl Default for FurnaceInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for FurnaceInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::ContainerOpenPacket;

        let pos = inventory.holder_position();

        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            self.container_type,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened furnace inventory {} at {:?}",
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
        tracing::debug!("Closed furnace inventory {}", inventory.bedrock_id());
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        use bedrock_protocol_rs::packet::ContainerSetDataPacket;

        // Convert Java furnace properties to Bedrock
        // Java properties:
        //   0 = fire lit time (current burn time remaining)
        //   1 = maximum fire lit time (total burn time for current fuel)
        //   2 = progress time (current cooking progress)
        //   3 = maximum progress time (total cooking time needed)
        //
        // Bedrock properties (via ContainerSetDataPacket):
        //   0 = Burn duration (1/current_burn * burn_time)
        //   1 = Burn ticks (burn_time - current_burn)
        //   2 = Current tick (progress)
        //   3 = Progress (max_progress)

        let bedrock_key = key; // Direct mapping for most properties
        let bedrock_value = value;

        let packet = ContainerSetDataPacket::new(
            inventory.bedrock_id() as i8,
            bedrock_key,
            bedrock_value,
        );
        session.send_packet(&packet);

        tracing::trace!(
            "Sent furnace property update: key={}, value={}",
            key,
            value
        );
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        match slot_data.container {
            // All ingredient slot types map to slot 0
            ContainerSlotType::FurnaceIngredient => 0,
            ContainerSlotType::FurnaceFuel => 1,
            ContainerSlotType::FurnaceResult => 2,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        if slot < self.size() as i32 {
            slot
        } else {
            self.base.java_slot_to_bedrock(slot)
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        match slot {
            0 => BedrockContainerSlot::new(self.ingredient_slot_type, 0),
            1 => BedrockContainerSlot::new(ContainerSlotType::FurnaceFuel, 1),
            2 => BedrockContainerSlot::new(ContainerSlotType::FurnaceResult, 2),
            _ => self.base.java_slot_to_bedrock_container(slot, inventory),
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        match java_slot {
            2 => SlotType::FurnaceOutput, // Output slot
            _ => SlotType::Normal,        // Input and fuel slots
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
