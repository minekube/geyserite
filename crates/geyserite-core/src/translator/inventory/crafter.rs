//! The crafter
//!
//! Ported from: org/geysermc/geyser/translator/inventory/CrafterInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/CrafterContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/CrafterInventoryTranslator.java

use std::collections::HashMap;

use bedrock_protocol_rs::packet::ContainerType;

use super::base::{InventoryTranslator, SlotTranslator, WindowSlot, PLAYER_INVENTORY_SIZE};
use super::block::storage_slots;
use crate::inventory::holder::BlockInventoryHolder;
use crate::inventory::updater::Updater;
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, InventoryHolder, SlotType};
use crate::session::GeyserSession;
use crate::util::block_entity_utils::update_block_entity;

const GRID_SIZE: i32 = 9;
/// Unlike in every other window, the result comes after the slots of the player
const JAVA_RESULT_SLOT: i32 = GRID_SIZE + PLAYER_INVENTORY_SIZE;
const BEDROCK_RESULT_SLOT: i32 = 50;

/// Property: whether the crafter is powered
const TRIGGERED_KEY: i32 = 9;
const TRIGGERED: i32 = 1;
const SLOT_ENABLED: i32 = 0;

pub struct CrafterTranslator {
    block: BlockInventoryHolder,
    grid: Vec<BedrockContainerSlot>,
}

pub fn translator() -> CrafterTranslator {
    CrafterTranslator {
        block: BlockInventoryHolder::new(
            "minecraft:crafter[crafting=true,orientation=down_east,triggered=true]",
            ContainerType::Crafter,
            &["minecraft:crafter"],
        ),
        grid: storage_slots(ContainerSlotType::LevelEntity, GRID_SIZE),
    }
}

impl SlotTranslator for CrafterTranslator {
    fn size(&self) -> i32 {
        GRID_SIZE + 1
    }

    fn player_offset(&self) -> i32 {
        GRID_SIZE
    }

    fn own_slots(&self) -> &[BedrockContainerSlot] {
        &self.grid
    }

    fn window_slot(&self, slot: i32) -> Option<WindowSlot> {
        match slot {
            0..GRID_SIZE => Some(WindowSlot::Own(slot as usize)),
            GRID_SIZE..JAVA_RESULT_SLOT => Some(WindowSlot::Player(slot as usize)),
            JAVA_RESULT_SLOT => Some(WindowSlot::Own(GRID_SIZE as usize)),
            _ => None,
        }
    }

    /// Nobody can take the result
    ///
    /// Ported from: `CrafterContainer.setItem`
    fn has_net_ids(&self, slot: i32) -> bool {
        slot != JAVA_RESULT_SLOT
    }

    fn java_slot_to_bedrock(&self, slot: i32) -> i32 {
        match slot {
            JAVA_RESULT_SLOT => BEDROCK_RESULT_SLOT,
            36.. => slot - 36,
            _ => slot,
        }
    }

    fn java_slot_to_bedrock_container(&self, slot: i32) -> BedrockContainerSlot {
        let container = match slot {
            0..GRID_SIZE => ContainerSlotType::LevelEntity,
            JAVA_RESULT_SLOT => ContainerSlotType::Crafter,
            36.. => ContainerSlotType::Hotbar,
            _ => ContainerSlotType::Inventory,
        };
        BedrockContainerSlot::new(container, self.java_slot_to_bedrock(slot))
    }

    fn slot_type(&self, slot: i32) -> SlotType {
        if slot == JAVA_RESULT_SLOT {
            SlotType::Output
        } else {
            SlotType::Normal
        }
    }
}

impl InventoryTranslator for CrafterTranslator {
    fn updater(&self) -> Updater {
        Updater::Crafter
    }

    fn block_holder(&self) -> Option<&BlockInventoryHolder> {
        Some(&self.block)
    }

    /// Tells which slots are enabled, and whether the crafter is powered
    fn update_property(&self, session: &GeyserSession, holder: &InventoryHolder, key: i32, value: i32) {
        let (triggered, disabled_slots, position) = {
            let mut inventory = holder.inventory_mut();
            if key == TRIGGERED_KEY {
                inventory.crafter_triggered = value == TRIGGERED;
            } else {
                inventory.set_crafter_slot(key, value == SLOT_ENABLED);
            }
            (
                inventory.crafter_triggered,
                inventory.crafter_disabled_slots(),
                inventory.holder_position(),
            )
        };
        // BDS sends neither the position nor the id. Some large amount of ticks is enough since
        // it'll be sent again as 0 when Java updates as not triggered.
        let ticks = if triggered { 10_000 } else { 0 };
        let tag = nbtx::Value::Compound(HashMap::from([
            ("crafting_ticks_remaining".to_string(), nbtx::Value::Int(ticks)),
            ("disabled_slots".to_string(), nbtx::Value::Short(disabled_slots)),
        ]));
        update_block_entity(session, &tag, position);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use bedrock_protocol_rs::packet::{InventoryContentPacket, InventorySlotPacket, VersionedPacket};

    use super::*;
    use crate::inventory::updater::container_id;
    use crate::inventory::{GeyserItemStack, Inventory};

    #[tokio::test]
    async fn the_client_gets_the_grid_then_the_player_and_then_the_result() {
        const ID: i32 = 2;
        let session = GeyserSession::for_test().await;
        let inventory = Inventory::with_title(ID, 46, None, String::new());
        let id = inventory.bedrock_id() as u32;
        let holder = InventoryHolder::new(inventory, Arc::new(translator()));
        session.sent_packets.lock().clear();
        holder.translator().update_inventory(&session, &holder);

        let kinds: Vec<_> = session.sent_packets.lock().iter().map(|packet| u32::from(packet[0])).collect();
        let (content, slot) = (InventoryContentPacket::packet_id(), InventorySlotPacket::packet_id());
        assert_eq!(kinds, [content, content, slot]);
        let contents = session.take_sent::<InventoryContentPacket>();
        let contents: Vec<_> = contents.iter().map(|packet| (packet.container_id, packet.contents.len())).collect();
        assert_eq!(contents, [(id, 9), (container_id::INVENTORY, 36)]);
        let result = &session.take_sent::<InventorySlotPacket>()[0];
        assert_eq!((result.container_id, result.slot), (id, 50));
    }

    #[tokio::test]
    async fn the_result_takes_no_net_id_from_the_others() {
        let session = GeyserSession::for_test().await;
        let holder = InventoryHolder::new(Inventory::with_title(2, 46, None, String::new()), Arc::new(translator()));
        let net_id = |slot, item| {
            holder.set_item(&session, slot, GeyserItemStack::new(item, 1));
            holder.item(&session, slot).net_id()
        };
        let first = net_id(0, 1);
        assert_eq!(net_id(JAVA_RESULT_SLOT, 1), 1);
        assert_eq!(net_id(1, 1), first + 1);
    }

    #[test]
    fn the_result_comes_after_the_player() {
        let crafter = translator();
        assert_eq!(crafter.window_size(), 46);
        assert_eq!(crafter.window_slot(8), Some(WindowSlot::Own(8)));
        assert_eq!(crafter.window_slot(9), Some(WindowSlot::Player(9)));
        assert_eq!(crafter.window_slot(44), Some(WindowSlot::Player(44)));
        assert_eq!(crafter.window_slot(45), Some(WindowSlot::Own(9)));
        assert_eq!(crafter.window_slot(46), None);
        assert_eq!(crafter.slot_type(45), SlotType::Output);
    }
}
