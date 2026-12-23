//! Player inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//!
//! The item stack requests of this inventory are handled in
//! `translator/protocol/bedrock/item_stack_request.rs`.

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{ContainerOpenPacket, InventoryContentPacket, InventorySlotPacket, ItemData};

use super::base::{InventoryTranslator, ItemStackRequestSlotData};
use crate::entity::base::Entity;
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, ContainerType, Inventory, SlotType};
use crate::session::GeyserSession;
use crate::text::GeyserLocale;
use crate::translator::item::ItemTranslator;

/// Container IDs used by Bedrock for the parts of the player inventory
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ContainerId.java
mod container_id {
    pub const INVENTORY: u32 = 0;
    pub const OFFHAND: u32 = 119;
    pub const ARMOR: u32 = 120;
    pub const UI: u32 = 124;
}

const CREATIVE: u32 = 1;

/// Translates the player's own inventory.
///
/// Java slots: 0 crafting output, 1-4 crafting input, 5-8 armor, 9-35 main inventory,
/// 36-44 hotbar, 45 offhand. Bedrock keeps hotbar (0-8) and main inventory (9-35) in one
/// container and has containers of their own for armor and offhand. The crafting input is part
/// of the UI container (28-31).
pub struct PlayerInventoryTranslator;

/// Where a Java slot is shown by Bedrock, `None` for the crafting output.
fn bedrock_slot(slot: usize) -> Option<(u32, u32)> {
    let (container, bedrock_slot) = match slot {
        1..=4 => (container_id::UI, slot + 27),
        5..=8 => (container_id::ARMOR, slot - 5),
        9..=35 => (container_id::INVENTORY, slot),
        36..=44 => (container_id::INVENTORY, slot - 36),
        45 => (container_id::OFFHAND, 0),
        _ => return None,
    };
    Some((container, bedrock_slot as u32))
}

fn item_data(session: &GeyserSession, inventory: &Inventory, slot: usize) -> ItemData {
    ItemTranslator::translate_to_bedrock(session, inventory.get_item(slot)).to_item_data()
}

/// Update the crafting grid for the player to hide/show the barriers in the creative inventory
///
/// Ported from: `PlayerInventoryTranslator.updateCraftingGrid`
pub fn update_crafting_grid(session: &GeyserSession, inventory: &Inventory) {
    for slot in 1..5 {
        let item = if session.game_mode() == CREATIVE {
            unusable_space_block(session, "geyser.inventory.unusable_item.creative")
        } else {
            item_data(session, inventory, slot)
        };
        session.send_packet(&InventorySlotPacket::new(container_id::UI, slot as u32 + 27, item));
    }
}

/// The item that marks a slot which does not exist on Java.
///
/// Ported from: `InventoryUtils.createUnusableSpaceBlock` and `getUnusableSpaceBlockDefinition`
fn unusable_space_block(session: &GeyserSession, description: &str) -> ItemData {
    let mappings = session.item_mappings();
    let configured = crate::geyser::Geyser::try_instance()
        .map(|geyser| geyser.config().gameplay.unusable_space_block.clone())
        .unwrap_or_else(|| "minecraft:barrier".to_string());
    let definition = mappings.get_bedrock_definition(&configured).unwrap_or_else(|| {
        tracing::error!("Invalid value {configured}. Resorting to barrier block.");
        mappings
            .get_bedrock_definition("minecraft:barrier")
            .expect("the barrier exists in every Bedrock version")
    });

    let text = |value: String| nbtx::Value::String(value);
    let name = format!(
        "§r{}",
        GeyserLocale::get_locale_string_log("geyser.inventory.unusable_item.name")
    );
    let lore = format!("§r§5{}", GeyserLocale::get_locale_string_log(description));
    let display = nbtx::Value::Compound(HashMap::from([
        ("Name".to_string(), text(name)),
        ("Lore".to_string(), nbtx::Value::List(vec![text(lore)])),
    ]));
    let mut item = ItemData::new(definition, 1, 0);
    item.nbt_data = crate::translator::item::item_nbt_bytes(nbtx::Value::Compound(HashMap::from([(
        "display".to_string(),
        display,
    )])));
    item
}

impl PlayerInventoryTranslator {
    /// Tells the client to show the inventory screen
    pub fn open(&self, session: &GeyserSession) {
        let position = Entity::bedrock_position(&*session.player_entity());
        session.send_packet(&ContainerOpenPacket {
            id: container_id::INVENTORY as i8,
            container_type: bedrock_protocol_rs::packet::ContainerType::Inventory,
            block_position_x: position.x.floor() as i32,
            block_position_y: position.y.floor() as i32,
            block_position_z: position.z.floor() as i32,
            unique_entity_id: -1,
        });
    }
}

impl InventoryTranslator for PlayerInventoryTranslator {
    fn size(&self) -> usize {
        46
    }

    fn grid_size(&self) -> i32 {
        4
    }

    fn can_reuse_inventory(&self, _: &GeyserSession, _: &Inventory, _: &Inventory) -> bool {
        true
    }

    fn prepare_inventory(&self, _: &GeyserSession, _: &mut Inventory) -> bool {
        true
    }

    // Opening and closing the player's own inventory is answered in
    // translator/protocol/bedrock/{interact,container_close}.rs.
    fn open_inventory(&self, session: &GeyserSession, _: &mut Inventory) {
        self.open(session);
    }

    fn close_inventory(&self, _: &GeyserSession, _: &mut Inventory, _: bool) {}

    fn update_property(&self, _: &GeyserSession, _: &mut Inventory, _: i32, _: i32) {}

    fn update_inventory(&self, session: &GeyserSession, inventory: &Inventory) {
        update_crafting_grid(session, inventory);

        let contents = |slots: &mut dyn Iterator<Item = usize>| {
            slots.map(|slot| item_data(session, inventory, slot)).collect::<Vec<_>>()
        };
        let packets = [
            (container_id::INVENTORY, contents(&mut (36..45).chain(9..36))),
            (container_id::ARMOR, contents(&mut (5..9))),
            (container_id::OFFHAND, contents(&mut (45..46))),
        ];
        for (container, contents) in packets {
            session.send_packet(&InventoryContentPacket::with_contents(container, contents));
        }
    }

    fn update_slot(&self, session: &GeyserSession, inventory: &Inventory, slot: usize) {
        let Some((container, bedrock_slot)) = bedrock_slot(slot) else {
            return;
        };
        let item = item_data(session, inventory, slot);
        if container == container_id::OFFHAND {
            session.send_packet(&InventoryContentPacket::with_contents(container, vec![item]));
        } else {
            session.send_packet(&InventorySlotPacket::new(container, bedrock_slot, item));
        }
    }

    fn bedrock_slot_to_java(&self, slot_data: &ItemStackRequestSlotData) -> i32 {
        let slot = slot_data.slot;
        match (slot_data.container, slot) {
            (
                ContainerSlotType::HotbarAndInventory
                | ContainerSlotType::Hotbar
                | ContainerSlotType::Inventory,
                0..=8,
            ) => slot + 36,
            (ContainerSlotType::Armor, 0..=3) => slot + 5,
            (ContainerSlotType::Offhand, _) => 45,
            (ContainerSlotType::CraftingInput, 28..=31) => slot - 27,
            (ContainerSlotType::CreatedOutput, _) => 0,
            _ => slot,
        }
    }

    fn java_slot_to_bedrock(&self, _: i32) -> i32 {
        -1
    }

    fn java_slot_to_bedrock_container(&self, slot: i32, _: &Inventory) -> BedrockContainerSlot {
        match slot {
            36..=44 => BedrockContainerSlot::new(ContainerSlotType::Hotbar, slot - 36),
            9..=35 => BedrockContainerSlot::new(ContainerSlotType::Inventory, slot),
            5..=8 => BedrockContainerSlot::new(ContainerSlotType::Armor, slot - 5),
            45 => BedrockContainerSlot::new(ContainerSlotType::Offhand, 1),
            1..=4 => BedrockContainerSlot::new(ContainerSlotType::CraftingInput, slot + 27),
            0 => BedrockContainerSlot::new(ContainerSlotType::CraftingOutput, 0),
            _ => panic!("Unknown bedrock slot"),
        }
    }

    fn get_slot_type(&self, java_slot: i32) -> SlotType {
        if java_slot == 0 {
            SlotType::Output
        } else {
            SlotType::Normal
        }
    }

    fn create_inventory(&self, _: &GeyserSession, _: String, _: i32, _: ContainerType) -> Inventory {
        unreachable!("the player inventory is created with the session")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn java_slots_go_to_the_bedrock_slots_that_show_them() {
        assert_eq!(bedrock_slot(0), None);
        assert_eq!(bedrock_slot(1), Some((124, 28)));
        assert_eq!(bedrock_slot(5), Some((120, 0)));
        assert_eq!(bedrock_slot(9), Some((0, 9)), "the main inventory comes after the hotbar");
        assert_eq!(bedrock_slot(35), Some((0, 35)));
        assert_eq!(bedrock_slot(36), Some((0, 0)), "the hotbar comes first");
        assert_eq!(bedrock_slot(44), Some((0, 8)));
        assert_eq!(bedrock_slot(45), Some((119, 0)));
    }

    #[test]
    fn a_requested_slot_is_the_one_that_was_shown() {
        let inventory = Inventory::new(0, 46, None);
        for slot in (1..=8).chain(9..=45) {
            let shown = PlayerInventoryTranslator.java_slot_to_bedrock_container(slot, &inventory);
            let request = ItemStackRequestSlotData { container: shown.container, slot: shown.slot, stack_network_id: 0 };
            assert_eq!(PlayerInventoryTranslator.bedrock_slot_to_java(&request), slot);
        }
    }
}
