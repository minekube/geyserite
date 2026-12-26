//! The player's own inventory
//!
//! Ported from: org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/PlayerInventoryTranslator.java
//!
//! What players do in creative mode is in `creative.rs`.

use std::collections::HashMap;
use std::time::Duration;

use bedrock_protocol_rs::packet::{
    ContainerOpenPacket, ContainerType, InventoryContentPacket, InventorySlotPacket, ItemData,
    UpdateBlockFlag, UpdateBlockPacket,
};

use super::base::{SlotTranslator, WindowSlot};
use crate::inventory::holder::block::{block_at, block_state_id, player_block_position};
use crate::inventory::updater::{container_id, player_slots};
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, SlotType};
use crate::session::GeyserSession;
use crate::skin::fake_head_provider::{update_head, HELMET_SLOT};
use crate::skin::Avatar;
use crate::text::GeyserLocale;
use crate::util::glider_utils::to_bedrock_chest;

const CREATIVE: u32 = 1;
const SIZE: i32 = 46;
const CHEST_SLOT: usize = 6;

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

fn item_data(session: &GeyserSession, slot: usize) -> ItemData {
    let item = session.player_inventory().read().get_item(slot).clone();
    let data = session.item_data(&item);
    if slot == CHEST_SLOT {
        to_bedrock_chest(session, &item, data)
    } else {
        data
    }
}

/// The server doesn't tell players again what they have put on themselves.
pub(crate) fn update_worn_head(session: &GeyserSession) {
    let helmet = session.player_inventory().read().get_item(HELMET_SLOT as usize).clone();
    update_head(session, Avatar::own(session), &helmet);
}

/// Update the crafting grid for the player to hide/show the barriers in the creative inventory
///
/// Ported from: `PlayerInventoryTranslator.updateCraftingGrid`
pub fn update_crafting_grid(session: &GeyserSession) {
    for slot in 1..5 {
        let item = if session.game_mode() == CREATIVE {
            unusable_space_block(session, "geyser.inventory.unusable_item.creative")
        } else {
            item_data(session, slot)
        };
        session.send_packet(&InventorySlotPacket::new(container_id::UI, slot as u32 + 27, item));
    }
}

/// The item that marks a slot which does not exist on Java.
///
/// Ported from: `InventoryUtils.createUnusableSpaceBlock` and `getUnusableSpaceBlockDefinition`
pub(crate) fn unusable_space_block(session: &GeyserSession, description: &str) -> ItemData {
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
        let (x, y, z) = player_block_position(session);
        session.send_packet(&ContainerOpenPacket {
            id: container_id::INVENTORY as i8,
            container_type: ContainerType::Inventory,
            block_position_x: x,
            block_position_y: y,
            block_position_z: z,
            unique_entity_id: -1,
        });
    }

    /// The client only closes this inventory by itself, so it has to enter a portal for that
    pub fn close(&self, session: &GeyserSession, force: bool) {
        if !force {
            return;
        }
        let position = player_block_position(session);
        let show = move |session: &GeyserSession, state: i32, flags: &[UpdateBlockFlag]| {
            let (x, y, z) = position;
            let mut packet = UpdateBlockPacket::new(x, y, z, session.bedrock_block_id(state));
            packet.flags = flags.iter().copied().collect();
            session.send_packet(&packet);
        };
        // Java keeps the last state of the block
        let portal = block_state_id("minecraft:nether_portal[axis=z]");
        show(session, portal, &[UpdateBlockFlag::Network]);
        session.schedule_in_event_loop(Duration::from_millis(50), move |session| {
            let block = block_at(&session, position);
            show(&session, block, &[UpdateBlockFlag::Network, UpdateBlockFlag::Priority]);
        });
    }

    pub fn update_inventory(&self, session: &GeyserSession) {
        update_crafting_grid(session);

        let packets: [(u32, Vec<usize>); 3] = [
            (container_id::INVENTORY, player_slots(9).map(|slot| slot as usize).collect()),
            (container_id::ARMOR, (5..9).collect()),
            (container_id::OFFHAND, vec![45]),
        ];
        for (container, slots) in packets {
            let contents = slots.into_iter().map(|slot| item_data(session, slot)).collect();
            session.send_packet(&InventoryContentPacket::with_contents(container, contents));
        }
        update_worn_head(session);
    }

    pub fn update_slot(&self, session: &GeyserSession, slot: i32) {
        let Some((container, bedrock_slot)) = bedrock_slot(slot as usize) else {
            return;
        };
        if slot == HELMET_SLOT {
            update_worn_head(session);
        }
        let item = item_data(session, slot as usize);
        if container == container_id::OFFHAND {
            session.send_packet(&InventoryContentPacket::with_contents(container, vec![item]));
        } else {
            session.send_packet(&InventorySlotPacket::new(container, bedrock_slot, item));
        }
    }
}

impl SlotTranslator for PlayerInventoryTranslator {
    fn size(&self) -> i32 {
        SIZE
    }

    fn window_size(&self) -> i32 {
        SIZE
    }

    fn grid_size(&self) -> i32 {
        4
    }

    fn hotbar_offset(&self) -> i32 {
        36
    }

    fn output_slot(&self) -> Option<i32> {
        Some(0)
    }

    fn window_slot(&self, slot: i32) -> Option<WindowSlot> {
        (0..SIZE).contains(&slot).then_some(WindowSlot::Player(slot as usize))
    }

    fn bedrock_slot_to_java(&self, container: ContainerSlotType, slot: i32) -> i32 {
        use ContainerSlotType::{
            Armor, CraftingInput, CreatedOutput, Hotbar, HotbarAndInventory, Inventory, Offhand,
        };
        match (container, slot) {
            (HotbarAndInventory | Hotbar | Inventory, 0..=8) => slot + 36,
            (Armor, 0..=3) => slot + 5,
            (Offhand, _) => 45,
            (CraftingInput, 28..=31) => slot - 27,
            (CreatedOutput, _) => 0,
            _ => slot,
        }
    }

    /// Java has no single answer either, the containers of the slots decide
    fn java_slot_to_bedrock(&self, _: i32) -> i32 {
        -1
    }

    fn java_slot_to_bedrock_container(&self, slot: i32) -> BedrockContainerSlot {
        let (container, slot) = match slot {
            36..=44 => (ContainerSlotType::Hotbar, slot - 36),
            5..=8 => (ContainerSlotType::Armor, slot - 5),
            45 => (ContainerSlotType::Offhand, 1),
            1..=4 => (ContainerSlotType::CraftingInput, slot + 27),
            0 => (ContainerSlotType::CraftingOutput, 0),
            _ => (ContainerSlotType::Inventory, slot),
        };
        BedrockContainerSlot::new(container, slot)
    }

    fn slot_type(&self, slot: i32) -> SlotType {
        if slot == 0 {
            SlotType::Output
        } else {
            SlotType::Normal
        }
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
        for slot in 1..SIZE {
            let shown = PlayerInventoryTranslator.java_slot_to_bedrock_container(slot);
            let requested =
                PlayerInventoryTranslator.bedrock_slot_to_java(shown.container, shown.slot);
            assert_eq!(requested, slot);
        }
    }
}
