//! Horses, donkeys, llamas and other animals that carry something
//!
//! Ported from: org/geysermc/geyser/translator/inventory/horse/AbstractMountInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/horse/MountInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/horse/ChestedHorseInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/horse/DonkeyInventoryTranslator.java
//! Ported from: org/geysermc/geyser/translator/inventory/horse/LlamaInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/horse
//!
//! These aren't registered for a type of container: the packet that opens them has a translator
//! of its own, see `translator/protocol/java/inventory/mount_screen_open.rs`.

use bedrock_protocol_rs::packet::InventoryContentPacket;

use super::base::{InventoryTranslator, SlotTranslator};
use crate::inventory::updater::{send_player_slots, Updater};
use crate::inventory::{BedrockContainerSlot, ContainerSlotType, InventoryHolder};
use crate::session::GeyserSession;

pub struct MountTranslator {
    slots: Vec<BedrockContainerSlot>,
    /// Java always has two slots - one for armor and one for saddle. Chested mounts on Bedrock
    /// only acknowledge one slot, which is this one.
    equip_slot: Option<i32>,
}

/// Animals without a chest
pub fn horse(size: i32) -> MountTranslator {
    let slots = (0..size).map(|slot| BedrockContainerSlot::new(ContainerSlotType::HorseEquip, slot));
    MountTranslator { slots: slots.collect(), equip_slot: None }
}

/// The saddle comes first
pub fn donkey(size: i32) -> MountTranslator {
    chested(size, 0)
}

/// The carpet is in the slot of the armor
pub fn llama(size: i32) -> MountTranslator {
    chested(size, 1)
}

fn chested(size: i32, equip_slot: i32) -> MountTranslator {
    let slots = (0..size).map(|slot| {
        if slot == equip_slot {
            BedrockContainerSlot::new(ContainerSlotType::HorseEquip, 0)
        } else {
            // Accommodate for the lack of one slot (saddle or armor)
            BedrockContainerSlot::new(ContainerSlotType::LevelEntity, slot - 1)
        }
    });
    MountTranslator { slots: slots.collect(), equip_slot: Some(equip_slot) }
}

impl SlotTranslator for MountTranslator {
    fn size(&self) -> i32 {
        self.slots.len() as i32
    }

    fn own_slots(&self) -> &[BedrockContainerSlot] {
        &self.slots
    }
}

impl InventoryTranslator for MountTranslator {
    fn updater(&self) -> Updater {
        Updater::Container
    }

    fn prepare_inventory(&self, _: &GeyserSession, _: &InventoryHolder) -> bool {
        true
    }

    fn open_inventory(&self, _: &GeyserSession, _: &InventoryHolder) {
        // Empty in Java too, the packet that shows the equipment opens it already
    }

    fn close_inventory(&self, _: &GeyserSession, _: &InventoryHolder, _: bool) {
        // Empty in Java too, there is no way to close it that the client listens to
    }

    fn update_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) {
        let Some(equip_slot) = self.equip_slot else {
            Updater::Container.update_inventory(session, holder);
            return;
        };
        send_player_slots(session, holder);
        let contents = std::iter::once(equip_slot)
            .chain(2..self.size())
            .map(|slot| session.item_data(&holder.item(session, slot)))
            .collect();
        let id = holder.bedrock_id() as u32;
        session.send_packet(&InventoryContentPacket::with_contents(id, contents));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chested_mounts_show_one_of_two_equipment_slots() {
        use ContainerSlotType::{HorseEquip, LevelEntity};
        let donkey = donkey(17);
        assert_eq!(donkey.java_slot_to_bedrock(0), 0);
        assert_eq!(donkey.java_slot_to_bedrock(2), 1, "the first slot of the chest");
        assert_eq!(donkey.bedrock_slot_to_java(HorseEquip, 0), 0);
        assert_eq!(donkey.bedrock_slot_to_java(LevelEntity, 1), 2);
        assert_eq!(donkey.bedrock_slot_to_java(LevelEntity, 15), 16);

        let llama = llama(5);
        assert_eq!(llama.java_slot_to_bedrock(1), 0);
        assert_eq!(llama.bedrock_slot_to_java(HorseEquip, 0), 1);
        assert_eq!(llama.bedrock_slot_to_java(LevelEntity, 3), 4);
        assert_eq!(llama.bedrock_slot_to_java(ContainerSlotType::Inventory, 9), 5);
    }

    #[test]
    fn horses_have_a_saddle_and_armor() {
        let horse = horse(2);
        assert_eq!(horse.bedrock_slot_to_java(ContainerSlotType::HorseEquip, 1), 1);
        assert_eq!(horse.java_slot_to_bedrock_container(1).slot, 1);
    }
}
