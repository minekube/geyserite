//! Shows the client what an inventory contains
//!
//! Ported from: org/geysermc/geyser/inventory/updater/InventoryUpdater.java
//! Ported from: org/geysermc/geyser/inventory/updater/UIInventoryUpdater.java
//! Ported from: org/geysermc/geyser/inventory/updater/ContainerInventoryUpdater.java
//! Ported from: org/geysermc/geyser/inventory/updater/ChestInventoryUpdater.java
//! Ported from: org/geysermc/geyser/inventory/updater/CrafterInventoryUpdater.java
//! Ported from: org/geysermc/geyser/inventory/updater/MountInventoryUpdater.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/updater

use bedrock_protocol_rs::packet::{InventoryContentPacket, InventorySlotPacket, ItemData};

use super::anvil_inventory_updater::{
    get_target_slot, hijack_repair_cost, is_renaming, update_inventory_state,
};
use crate::inventory::InventoryHolder;
use crate::session::GeyserSession;
use crate::translator::inventory::player::unusable_space_block;

/// Container ids of Bedrock that don't belong to a window
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/ContainerId.java
pub mod container_id {
    pub const INVENTORY: u32 = 0;
    pub const OFFHAND: u32 = 119;
    pub const ARMOR: u32 = 120;
    pub const UI: u32 = 124;
}

/// Bedrock's slot for the result of a recipe. The client fills it itself.
const OUTPUT_SLOT: i32 = 50;

/// Where Bedrock shows the slots of a container. Those of the player are always the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Updater {
    /// In a container of its own
    Container,
    /// Among the slots of Bedrock's UI, as with most workstations
    Ui,
    /// In a container that Bedrock only knows with the given amount of slots
    Chest { padded_size: usize },
    Crafter,
    Anvil,
}

fn send_slot(session: &GeyserSession, container: u32, slot: i32, item: ItemData) {
    session.send_packet(&InventorySlotPacket::new(container, slot as u32, item));
}

/// The items of the player as Bedrock orders them: the hotbar comes first
pub fn player_slots(offset: i32) -> impl Iterator<Item = i32> {
    (offset + 27..offset + 36).chain(offset..offset + 27)
}

/// Shows the slots of the window that belong to the player
pub fn send_player_slots(session: &GeyserSession, holder: &InventoryHolder) {
    let contents = player_slots(holder.translator().player_offset())
        .map(|slot| session.item_data(&holder.item(session, slot)))
        .collect();
    session.send_packet(&InventoryContentPacket::with_contents(container_id::INVENTORY, contents));
}

impl Updater {
    pub fn update_inventory(self, session: &GeyserSession, holder: &InventoryHolder) {
        let translator = holder.translator();
        let item = |slot| session.item_data(&holder.item(session, slot));

        // The crafter shows its grid first
        if !matches!(self, Self::Crafter) {
            send_player_slots(session, holder);
        }

        let send_contents = |contents| {
            let id = holder.bedrock_id() as u32;
            session.send_packet(&InventoryContentPacket::with_contents(id, contents));
        };
        // The slots the container has a place for
        let own_contents = |size: i32| {
            let mut contents = vec![ItemData::air(); size as usize];
            for slot in 0..size {
                if let Some(shown) = contents.get_mut(translator.java_slot_to_bedrock(slot) as usize) {
                    *shown = item(slot);
                }
            }
            contents
        };

        match self {
            Self::Container => send_contents(own_contents(translator.size())),
            Self::Chest { padded_size } => {
                let mut contents = own_contents(translator.size());
                contents.resize_with(padded_size, || {
                    unusable_space_block(session, "geyser.inventory.unusable_item.slot")
                });
                send_contents(contents);
            }
            Self::Crafter => {
                send_contents(own_contents(translator.player_offset()));
                send_player_slots(session, holder);
                // The result doesn't come after the grid
                self.update_slot(session, holder, translator.window_size() - 1);
            }
            Self::Ui => {
                for slot in 0..translator.size() {
                    let bedrock_slot = translator.java_slot_to_bedrock(slot);
                    if bedrock_slot != OUTPUT_SLOT {
                        send_slot(session, container_id::UI, bedrock_slot, item(slot));
                    }
                }
            }
            Self::Anvil => {
                update_inventory_state(session, &holder.inventory());
                let target = get_target_slot(session, &holder.inventory());
                for slot in 0..2 {
                    if slot == target {
                        update_anvil_target(session, holder, slot);
                    } else {
                        let bedrock_slot = translator.java_slot_to_bedrock(slot);
                        send_slot(session, container_id::UI, bedrock_slot, item(slot));
                    }
                }
            }
        }
    }

    pub fn update_slot(self, session: &GeyserSession, holder: &InventoryHolder, slot: i32) {
        let translator = holder.translator();
        let send = |container, slot| {
            let item = session.item_data(&holder.item(session, slot));
            send_slot(session, container, translator.java_slot_to_bedrock(slot), item);
        };

        if matches!(translator.window_slot(slot), Some(crate::translator::inventory::WindowSlot::Player(_))) {
            send(container_id::INVENTORY, slot);
            return;
        }
        match self {
            Self::Container | Self::Chest { .. } | Self::Crafter => send(holder.bedrock_id() as u32, slot),
            Self::Ui => send(container_id::UI, slot),
            Self::Anvil => {
                update_inventory_state(session, &holder.inventory());
                let last_target = holder.inventory().anvil_last_target_slot();
                let target = get_target_slot(session, &holder.inventory());
                if target != slot {
                    send(container_id::UI, slot);
                } else if last_target != slot && last_target != -1 {
                    // Remove the changes from the previous target
                    send(container_id::UI, last_target);
                }
                update_anvil_target(session, holder, target);
            }
        }
    }
}

/// Sends the item whose repair cost makes Bedrock show the level cost that Java wants
///
/// Ported from: `AnvilInventoryUpdater.updateTargetSlot`
fn update_anvil_target(session: &GeyserSession, holder: &InventoryHolder, slot: i32) {
    let item = session.item_data(&holder.item(session, slot));
    let item = {
        let inventory = holder.inventory();
        if slot == 0 && is_renaming(session, &inventory, true) {
            // Can't change the repair cost because it resets the name field on Bedrock
            return;
        }
        inventory.set_anvil_last_target_slot(slot);
        hijack_repair_cost(session, &inventory, item)
    };
    send_slot(session, container_id::UI, holder.translator().java_slot_to_bedrock(slot), item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bedrock_gets_the_hotbar_before_the_main_inventory() {
        let slots: Vec<_> = player_slots(27).collect();
        assert_eq!(slots.len(), 36);
        assert_eq!(slots[..9], (54..63).collect::<Vec<_>>());
        assert_eq!(slots[9..], (27..54).collect::<Vec<_>>());
    }
}
