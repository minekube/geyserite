//! Enchanting table inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/EnchantingInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/EnchantingInventoryTranslator.java
//!
//! Handles the 2-slot enchanting table inventory:
//! - Slot 0: Item to enchant
//! - Slot 1: Lapis lazuli (material)
//!
//! Also tracks the 3 enchantment options with their XP cost, enchantment type, and level.

use crate::inventory::{
    BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType,
};
use crate::session::GeyserSession;
use crate::translator::inventory::{
    BaseInventoryTranslator, InventoryTranslator, ItemStackRequestSlotData,
};

/// Enchanting table inventory translator
///
/// Slot mappings:
/// - Java slot 0 → Bedrock ENCHANTING_INPUT slot 14
/// - Java slot 1 → Bedrock ENCHANTING_MATERIAL slot 15
///
/// Properties (3 enchantment slots):
/// - Keys 0, 1, 2: XP cost for slots 0, 1, 2
/// - Keys 4, 5, 6: Enchantment type for slots 0, 1, 2
/// - Keys 7, 8, 9: Enchantment level for slots 0, 1, 2
pub struct EnchantingInventoryTranslator {
    base: BaseInventoryTranslator,
}

impl EnchantingInventoryTranslator {
    pub fn new() -> Self {
        Self {
            base: BaseInventoryTranslator::new(2),
        }
    }
}

impl Default for EnchantingInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

// Property key bases for enchantment data
// Each slot (0, 1, 2) uses base + slot_index
const PROP_ENCHANT_XP_BASE: i32 = 100;    // 100, 101, 102 for slots 0, 1, 2
const PROP_ENCHANT_TYPE_BASE: i32 = 103;  // 103, 104, 105 for slots 0, 1, 2
const PROP_ENCHANT_LEVEL_BASE: i32 = 106; // 106, 107, 108 for slots 0, 1, 2

impl InventoryTranslator for EnchantingInventoryTranslator {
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
            BedrockContainerType::Enchantment,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

        // Initialize enchant options storage using numeric property keys
        // Layout: 100-102 = XP cost, 103-105 = type, 106-108 = level
        for i in 0..3 {
            inventory.set_property(PROP_ENCHANT_XP_BASE + i, 0);
            inventory.set_property(PROP_ENCHANT_TYPE_BASE + i, -1);
            inventory.set_property(PROP_ENCHANT_LEVEL_BASE + i, 0);
        }

        inventory.set_displayed(true);
        tracing::debug!(
            "Opened enchanting table inventory {} at {:?}",
            inventory.bedrock_id(),
            pos
        );
    }

    fn close_inventory(&self, _: &GeyserSession, inventory: &mut Inventory, _: bool) {
        // Enchanting table doesn't send ContainerClosePacket - session and force unused.
        inventory.set_displayed(false);
        tracing::debug!("Closed enchanting table inventory {}", inventory.bedrock_id());
    }

    fn update_property(&self, session: &GeyserSession, inventory: &mut Inventory, key: i32, value: i32) {
        // Java properties:
        // 0, 1, 2 = XP cost for enchant slots 0, 1, 2
        // 4, 5, 6 = Enchantment type for slots 0, 1, 2
        // 7, 8, 9 = Enchantment level for slots 0, 1, 2
        let (slot_index, prop_base, should_update) = match key {
            0 => (0, PROP_ENCHANT_XP_BASE, false),
            1 => (1, PROP_ENCHANT_XP_BASE, false),
            2 => (2, PROP_ENCHANT_XP_BASE, false),
            4 => (0, PROP_ENCHANT_TYPE_BASE, false),
            5 => (1, PROP_ENCHANT_TYPE_BASE, false),
            6 => (2, PROP_ENCHANT_TYPE_BASE, false),
            7 => (0, PROP_ENCHANT_LEVEL_BASE, true), // Update after level is set
            8 => (1, PROP_ENCHANT_LEVEL_BASE, true),
            9 => (2, PROP_ENCHANT_LEVEL_BASE, true),
            _ => return,
        };

        // For enchantment type, we need to convert Java enchant ID to Bedrock
        let stored_value = if prop_base == PROP_ENCHANT_TYPE_BASE {
            // Convert Java enchantment registry ID to Bedrock enchantment ID
            // Returns -1 if no Bedrock equivalent exists
            session.registry_cache().read().bedrock_enchantment_id(value)
        } else {
            value
        };

        // Store the property using numeric key
        inventory.set_property(prop_base + slot_index, stored_value);

        // Only send update packet after the level property is set
        // Java sends properties individually, so we batch them
        if should_update {
            use bedrock_protocol_rs::packet::{
                PlayerEnchantOptionsPacket, EnchantOptionData, EnchantData,
            };

            let mut options = Vec::new();

            // Build the 3 enchantment options
            for i in 0..3 {
                let xp_cost = inventory.get_property(PROP_ENCHANT_XP_BASE + i);
                let enchant_type = inventory.get_property(PROP_ENCHANT_TYPE_BASE + i);
                let enchant_level = inventory.get_property(PROP_ENCHANT_LEVEL_BASE + i);

                if xp_cost > 0 && enchant_type >= 0 {
                    // Create enchant data for the primary enchantment
                    let enchant = EnchantData::new(
                        enchant_type as u32,
                        enchant_level as u8,
                    );

                    // Create the option - using enchant net ID based on slot
                    let option = EnchantOptionData::new(
                        xp_cost as u32,
                        i, // primary_slot
                        vec![enchant], // enchants0 = primary enchant
                        vec![],        // enchants1 = empty
                        vec![],        // enchants2 = empty
                        String::new(), // enchant_name - not shown on Bedrock
                        (i + 1) as u32, // enchant_net_id
                    );
                    options.push(option);
                }
            }

            let packet = PlayerEnchantOptionsPacket::with_options(options);
            session.send_packet(&packet);

            tracing::debug!(
                "Sent enchant options for inventory {}",
                inventory.bedrock_id()
            );
        }
    }

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        self.base.update_inventory(session, inventory);
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        self.base.update_slot(session, inventory, slot);
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        match slot_data.container {
            ContainerSlotType::EnchantingInput => 0,
            ContainerSlotType::EnchantingMaterial => 1,
            _ => self.base.bedrock_slot_to_java(slot_data),
        }
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        match slot {
            0 => 14, // Input
            1 => 15, // Material (lapis)
            _ => self.base.java_slot_to_bedrock(slot),
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, inventory: &Inventory) -> BedrockContainerSlot {
        match slot {
            0 => BedrockContainerSlot::new(ContainerSlotType::EnchantingInput, 14),
            1 => BedrockContainerSlot::new(ContainerSlotType::EnchantingMaterial, 15),
            _ => self.base.java_slot_to_bedrock_container(slot, inventory),
        }
    }

    fn get_slot_type(&self, _: i32) -> SlotType {
        // All enchanting table slots are normal type - slot number unused.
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
