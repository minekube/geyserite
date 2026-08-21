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
    BedrockContainerSlot, BedrockEnchantment, ContainerSlotType, ContainerType, EnchantOptionField,
    EnchantOptionState, Inventory, SlotType,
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

impl InventoryTranslator for EnchantingInventoryTranslator {
    fn size(&self) -> usize {
        self.base.size()
    }

    fn prepare_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) -> bool {
        self.base.prepare_inventory(session, inventory)
    }

    fn open_inventory(&self, session: &GeyserSession, inventory: &mut Inventory) {
        use bedrock_protocol_rs::packet::{
            ContainerOpenPacket, ContainerType as BedrockContainerType,
        };

        let pos = inventory.holder_position();

        let packet = ContainerOpenPacket::for_block(
            inventory.bedrock_id() as i8,
            BedrockContainerType::Enchantment,
            pos.0,
            pos.1,
            pos.2,
        );
        session.send_packet(&packet);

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
        tracing::debug!(
            "Closed enchanting table inventory {}",
            inventory.bedrock_id()
        );
    }

    fn update_property(
        &self,
        session: &GeyserSession,
        inventory: &mut Inventory,
        key: i32,
        value: i32,
    ) {
        // Java properties:
        // 0, 1, 2 = XP cost for enchant slots 0, 1, 2
        // 4, 5, 6 = Enchantment type for slots 0, 1, 2
        // 7, 8, 9 = Enchantment level for slots 0, 1, 2
        let (slot_index, field, should_update) = match key {
            0 => (0, EnchantOptionField::XpCost, false),
            1 => (1, EnchantOptionField::XpCost, false),
            2 => (2, EnchantOptionField::XpCost, false),
            4 => (0, EnchantOptionField::BedrockEnchantIndex, false),
            5 => (1, EnchantOptionField::BedrockEnchantIndex, false),
            6 => (2, EnchantOptionField::BedrockEnchantIndex, false),
            7 => (0, EnchantOptionField::Level, true), // Java emits after level arrives
            8 => (1, EnchantOptionField::Level, true),
            9 => (2, EnchantOptionField::Level, true),
            _ => return,
        };

        // For enchantment type, we need to convert Java enchant ID to Bedrock
        let stored_value = if matches!(field, EnchantOptionField::BedrockEnchantIndex) {
            // Convert Java enchantment registry ID to Bedrock enchantment ID
            // Returns -1 if no Bedrock equivalent exists
            session
                .registry_cache()
                .read()
                .bedrock_enchantment_id(value)
        } else {
            value
        };

        inventory.update_enchant_option(slot_index, field, stored_value);

        // Only send update packet after the level property is set
        // Java sends properties individually, so we batch them
        if should_update && inventory.take_enchant_option(slot_index).is_some() {
            use bedrock_protocol_rs::packet::PlayerEnchantOptionsPacket;

            // Java replaces the changed entry but always sends its fixed three-option cache.
            // In particular, Java-only enchantments remain selectable via INVALID instead of
            // disappearing from this packet.
            let state = inventory.enchant_options()[slot_index];
            inventory.set_enchant_option_data(slot_index, build_enchant_option(session, state));
            let packet =
                PlayerEnchantOptionsPacket::with_options(inventory.enchant_option_data().to_vec());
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

    fn java_slot_to_bedrock_container(
        &self,
        slot: i32,
        inventory: &Inventory,
    ) -> BedrockContainerSlot {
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
        self.base
            .create_inventory(session, name, window_id, container_type)
    }
}

const ENCHANT_NAMES: [&str; 42] = [
    "tougher armor",
    "lukeeey",
    "fall better",
    "explode less",
    "camo toy",
    "armor stab",
    "breathe better",
    "water walk",
    "rtm five one six",
    "oof ouch owie",
    "enemy on fire",
    "spider sad",
    "aj ferguson",
    "redned",
    "more items thx",
    "fast tool",
    "give me block",
    "less breaky break",
    "cube craft",
    "strong arrow",
    "fist arrow",
    "spicy arrow",
    "many many arrows",
    "geyser",
    "come here fish",
    "you are elsa",
    "xp heals tools",
    "tim two zero three",
    "dragon proxy waz here",
    "stabby stab",
    "supreme mortal",
    "i like this",
    "avatar i guess",
    "more arrows",
    "in and out",
    "irauri ingot",
    "fly finder seventeen",
    "fast walk nether",
    "davchoo",
    "onechris",
    "death bringer thirteen",
    "kastle",
];

/// Port of `GeyserEnchantOption.build`.
fn build_enchant_option(
    session: &GeyserSession,
    option: EnchantOptionState,
) -> bedrock_protocol_rs::packet::EnchantOptionData {
    use bedrock_protocol_rs::packet::{EnchantData, EnchantOptionData};
    let enchants = if option.level == -1 {
        vec![]
    } else if option.bedrock_enchant_index == -1 {
        vec![EnchantData::new(BedrockEnchantment::INVALID as u32, 1)]
    } else {
        vec![EnchantData::new(
            option.bedrock_enchant_index as u32,
            option.level as u8,
        )]
    };
    let name = if option.bedrock_enchant_index == -1 {
        "eclipselikesshells".to_string()
    } else {
        ENCHANT_NAMES
            .get(option.bedrock_enchant_index as usize)
            .copied()
            .unwrap_or("eclipselikesshells")
            .to_string()
    };
    EnchantOptionData::new(
        option.xp_cost as u32,
        option.java_index as i32 + 16,
        vec![],
        enchants,
        vec![],
        name,
        if option.level == -1 {
            0
        } else {
            session.next_item_net_id() as u32
        },
    )
}
