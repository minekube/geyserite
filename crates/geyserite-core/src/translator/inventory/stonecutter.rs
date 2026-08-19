//! Stonecutter inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/StonecutterInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/StonecutterInventoryTranslator.java
//!
//! Handles stonecutter inventory with 1 input slot and 1 output slot.
//!
//! ## Known gap: Bedrock `ItemStackRequest` handling (`CraftRecipeAction`, quick-move-output)
//!
//! Java's `StonecutterInventoryTranslator.translateRequests` handles the Bedrock
//! `ItemStackRequest` sent when a player selects/crafts a stonecutter recipe (`CraftRecipeAction`
//! against `session.getStonecutterRecipes()`) and, per upstream commit
//! bf93cc308a8b3da35c26d895839723e94bed72da / 3e92818a2b7fac78af0beaa41dd0276d27f9d90d ("feat:
//! LEFT_SHIFT implementation and handling within stonecutters (#5195) (#6222)"), also handles
//! shift-clicking the crafted result directly into the player's inventory (detecting a
//! `TransferItemStackRequestAction` from `CREATED_OUTPUT` and building a `ClickPlan` with
//! `Click.LEFT_SHIFT` to simulate it, matching `data.getNumberOfRequestedCrafts() > 1`).
//!
//! None of `translateRequests`/`acceptRequest`/`rejectRequest`/`CraftRecipeAction` exists in
//! this port yet - `InventoryTranslator` has no `ItemStackRequest`-handling method at all, so
//! there is no bedrock-side stonecutter crafting pipeline to hook the shift-click case into.
//! This predates the two commits above; they're not the source of the gap, just where it was
//! last touched upstream. The `Click::LeftShift` simulation itself (`ClickPlan::fill_partial_stacks`
//! / `fill_empty_slots`) is ported and generically correct - see `inventory/click/click_plan.rs`
//! - only the stonecutter-specific request wiring that would call into it is missing.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;

use super::base::{BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData};

/// Translator for stonecutter inventories
pub struct StonecutterInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl StonecutterInventoryTranslator {
    /// Create a new stonecutter translator
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(2), // 1 input + 1 output
        }
    }
}

impl Default for StonecutterInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for StonecutterInventoryTranslator {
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
            BedrockContainerType::Stonecutter,
            pos.0,
            pos.1,
            pos.2,
        );

        session.send_packet(&packet);
        inventory.set_displayed(true);
        tracing::debug!(
            "Opened stonecutter inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Force parameter unused - stonecutter always sends close packet.
        use bedrock_protocol_rs::packet::{ContainerClosePacket, ContainerType as BedrockContainerType};

        let packet = ContainerClosePacket::server_close_with_type(
            inventory.bedrock_id() as i8,
            BedrockContainerType::Stonecutter,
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
            ContainerSlotType::StonecutterInput => 0,
            ContainerSlotType::StonecutterResult | ContainerSlotType::CreatedOutput => 1,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        match java_slot {
            0 => 3, // Input
            1 => 50, // Output
            _ => self.base.java_slot_to_bedrock(java_slot),
        }
    }

    fn java_slot_to_bedrock_container(
        &self,
        java_slot: i32,
        inventory: &Inventory,
    ) -> BedrockContainerSlot {
        match java_slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::StonecutterInput, 3),
            1 => BedrockContainerSlot::new(ContainerSlotType::StonecutterResult, 50),
            _ => self.base.java_slot_to_bedrock_container(java_slot, inventory),
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        match java_slot {
            1 => SlotType::Output,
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
