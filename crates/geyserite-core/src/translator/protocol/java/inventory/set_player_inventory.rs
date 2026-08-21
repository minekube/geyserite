//! Java set player inventory translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaSetPlayerInventoryTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaSetPlayerInventoryTranslator.java
//!
//! Handles setting individual slots in the player's inventory.
//! Added in 1.21.3 for item pickup in survival mode.

use bedrock_protocol_rs::packet::InventorySlotPacket;

pub use geyserite_protocol_java::packets::clientbound::ClientboundSetPlayerInventoryPacket;

use crate::inventory::item_stack::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;

/// Translator for Java set player inventory packets
pub struct JavaSetPlayerInventoryTranslator;

impl PacketTranslator<ClientboundSetPlayerInventoryPacket> for JavaSetPlayerInventoryTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSetPlayerInventoryPacket) {
        let slot_raw = packet.slot;

        // Java slots 41/42 (body/saddle equipment, added alongside this packet in 1.21.3+) have
        // no equivalent slot in Bedrock's player inventory container: Bedrock represents that
        // equipment via entity equipment packets (see JavaAddEntityTranslator::update_armor),
        // not container slot 0. Passing them through unmapped would also actively corrupt state:
        // this translator only remaps Java's hotbar range (0-8) below and otherwise reuses the
        // raw Java slot index directly, and 41/42 land inside `PlayerInventory`'s Bedrock-layout
        // HOTBAR range (36-44, see inventory/player_inventory.rs) - so without this guard, a
        // body/saddle update would silently overwrite a real hotbar item. The pinned upstream
        // Java translator (GeyserMC/Geyser@4c9ca8ab) has no equivalent guard - GeyserMC/Geyser#6118
        // tracks this as still unresolved upstream, not something already fixed there to port.
        if slot_raw == 41 || slot_raw == 42 {
            return;
        }

        let mut slot = slot_raw as usize;

        // As of 1.21.3 - can be replicated in vanilla server survival by picking
        // an item in-world in your inventory not in your hotbar.
        // Slots 0-8 are hotbar, need to apply offset
        if slot <= 8 {
            slot = session.player_inventory().read().offset_for_hotbar(slot);
        }

        // Validate slot is within bounds
        let inventory_size = session.player_inventory().read().size();
        if slot >= inventory_size {
            tracing::warn!(
                "SetPlayerInventoryPacket sent with slot {} that exceeds inventory size {}",
                packet.slot,
                inventory_size
            );
            return;
        }

        // Preserve the full decoded data-component patch. Charged crossbows depend on the
        // `charged_projectiles` component being present when PlayerInventory stores this item.
        let mut new_item = convert_item_stack(&packet.item);

        // Initialize bundle cache if the item is a bundle
        if !packet.item.is_empty() {
            let is_bundle = session.tag_cache().is_bundle(packet.item.item_id);
            session
                .bundle_cache()
                .write()
                .initialize(&mut new_item, is_bundle);
        }

        // Set the item in the player inventory
        session.set_player_inventory_item(slot, new_item.clone());

        // Translate item to Bedrock format and send InventorySlotPacket
        let bedrock_item = ItemTranslator::translate_to_bedrock(session, &new_item);
        let item_data = bedrock_item.to_item_data();

        // Container ID 0 is the player inventory
        let slot_packet = InventorySlotPacket::new(0, slot as u32, item_data);
        session.send_packet(&slot_packet);

        if !packet.item.is_empty() {
            tracing::debug!(
                "Set player inventory slot {} to {} x{}",
                slot,
                packet.item.item_id,
                packet.item.count
            );
        } else {
            tracing::debug!("Cleared player inventory slot {}", slot);
        }
    }
}

fn convert_item_stack(
    item: &geyserite_protocol_java::packets::clientbound::ItemStackJava,
) -> GeyserItemStack {
    if item.is_empty() {
        GeyserItemStack::EMPTY
    } else if item.data_components.is_empty() {
        GeyserItemStack::from_item_stack(item.item_id, item.count)
    } else {
        GeyserItemStack::with_data_components(
            item.item_id,
            item.count,
            item.data_components.clone(),
        )
    }
}

impl JavaSetPlayerInventoryTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSetPlayerInventoryTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hotbar_slot() {
        let packet = ClientboundSetPlayerInventoryPacket {
            slot: 0, // First hotbar slot
            item: geyserite_protocol_java::packets::clientbound::ItemStackJava {
                item_id: 1,
                count: 1,
                data_components: geyserite_protocol_java::data::DataComponents::new(),
            },
        };
        assert_eq!(packet.slot, 0);
    }

    #[test]
    fn test_inventory_slot() {
        let packet = ClientboundSetPlayerInventoryPacket {
            slot: 9, // First non-hotbar slot
            item: geyserite_protocol_java::packets::clientbound::ItemStackJava::empty(),
        };
        assert_eq!(packet.slot, 9);
    }

    #[test]
    fn charged_projectiles_component_is_preserved() {
        use geyserite_protocol_java::data::{
            DataComponentType, DataComponentValue, DataComponents,
        };
        use geyserite_protocol_java::packets::clientbound::ItemStackJava;

        let mut components = DataComponents::new();
        components.put(
            DataComponentType::ChargedProjectiles,
            DataComponentValue::ItemStackList(vec![geyserite_protocol_java::data::ItemStackTemplate {
                item_id: 7,
                count: 1,
                data_components: DataComponents::new(),
            }]),
        );
        let item = ItemStackJava {
            item_id: 7,
            count: 1,
            data_components: components,
        };

        let converted = convert_item_stack(&item);
        assert!(matches!(
            converted.get_component(
                "minecraft:crossbow",
                &crate::session::cache::ComponentCache::new(),
                DataComponentType::ChargedProjectiles,
            ),
            Some(DataComponentValue::ItemStackList(stacks)) if stacks.len() == 1
        ));
    }
}
