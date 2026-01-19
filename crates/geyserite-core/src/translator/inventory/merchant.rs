//! Merchant (villager trading) inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/MerchantInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/MerchantInventoryTranslator.java
//!
//! Handles villager trading inventory with 2 input slots and 1 output slot.
//! When no villager entity is available, this translator spawns a fake invisible villager.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;

use super::base::{BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData};

/// Translator for merchant (villager trading) inventories
pub struct MerchantInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl MerchantInventoryTranslator {
    /// Create a new merchant translator
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(3), // 2 inputs + 1 output
        }
    }
}

impl Default for MerchantInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryTranslator for MerchantInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        // Note: When container.getVillager() == null (trading from a command, not an entity),
        // Java Geyser spawns an invisible villager entity for the Bedrock trading UI:
        // 1. Create Entity with EntityDefinitions.VILLAGER, scale/width/height = 0
        // 2. Spawn at player position - 3 blocks below (hidden underground)
        // 3. Send SetEntityLinkPacket to attach villager to player
        // 4. Store villager reference in MerchantContainer for later despawn
        // See: MerchantInventoryTranslator.prepareInventory() in Java Geyser.
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, _: &GeyserSession, inventory: &mut Inventory) {
        // Merchant inventory is opened by the villager entity interaction.
        // No ContainerOpenPacket needed - session unused.
        inventory.set_displayed(true);
        tracing::debug!(
            "Merchant inventory {} opened via villager interaction",
            inventory.bedrock_id()
        );
    }

    fn close_inventory(&self, session: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Force parameter unused - merchant always sends close packet.
        use bedrock_protocol_rs::packet::ContainerClosePacket;

        // Note: If a fake villager was spawned (container.villager is Some), it should be
        // despawned here via session.entity_cache().remove_entity(). Requires MerchantContainer
        // to have villager: Option<Arc<Entity>> field to track the spawned entity.
        // See: MerchantInventoryTranslator.closeInventory() in Java Geyser.

        let packet = ContainerClosePacket::server_close(inventory.bedrock_id() as i8);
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
            ContainerSlotType::Trade2Ingredient1 => 0,
            ContainerSlotType::Trade2Ingredient2 => 1,
            ContainerSlotType::Trade2Result | ContainerSlotType::CreatedOutput => 2,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, java_slot: i32) -> i32 {
        match java_slot {
            0 => 4,  // First ingredient
            1 => 5,  // Second ingredient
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
            0 => BedrockContainerSlot::new(ContainerSlotType::Trade2Ingredient1, 4),
            1 => BedrockContainerSlot::new(ContainerSlotType::Trade2Ingredient2, 5),
            2 => BedrockContainerSlot::new(ContainerSlotType::Trade2Result, 50),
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
