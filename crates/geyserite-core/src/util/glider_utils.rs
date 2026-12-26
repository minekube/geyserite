//! Gliders that aren't an elytra
//!
//! Ported from: org/geysermc/geyser/util/GliderUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/GliderUtils.java

use bedrock_protocol_rs::packet::ItemData;
use geyserite_protocol_java::data::{DataComponentType, EquipmentSlot};

use crate::inventory::GeyserItemStack;
use crate::session::GeyserSession;
use crate::translator::item::item_nbt_bytes;

const ELYTRA_DURABILITY: i32 = 432;

/// Whether this is a glider for the chest slot. Java glides with any slot that the equippable
/// component names, but Bedrock only with an elytra in the chest slot.
pub fn is_glider(stack: &GeyserItemStack) -> bool {
    stack.has_component(DataComponentType::Glider)
        && stack.is_equippable_in(EquipmentSlot::Chestplate)
}

/// The item of the chest slot as Bedrock should see it: an elytra if it's a glider that would be
/// something else.
pub fn to_bedrock_chest(
    session: &GeyserSession,
    stack: &GeyserItemStack,
    mut item: ItemData,
) -> ItemData {
    if !is_glider(stack) {
        return item;
    }
    let mappings = session.item_mappings();
    let Some(elytra) = mappings.get_bedrock_definition("minecraft:elytra") else {
        return item;
    };
    if item.runtime_id == elytra {
        return item;
    }
    item.runtime_id = elytra;

    // Bedrock stops gliding when the elytra is about to break, so keep the durability ratio
    let max_damage = stack.max_damage();
    if max_damage > 0 && max_damage != ELYTRA_DURABILITY {
        if let Ok(nbtx::Value::Compound(mut tag)) = nbtx::from_le_bytes(&mut item.nbt_data.as_slice()) {
            if let Some(nbtx::Value::Int(damage)) = tag.get_mut("Damage") {
                let scaled = *damage as f32 * ELYTRA_DURABILITY as f32 / max_damage as f32;
                // Rounds like Java's `Math.round`
                *damage = ((scaled + 0.5).floor() as i32).min(ELYTRA_DURABILITY - 1);
                item.nbt_data = item_nbt_bytes(nbtx::Value::Compound(tag));
            }
        }
    }
    item
}

#[cfg(test)]
mod tests {
    use bedrock_protocol_rs::packet::{InventoryContentPacket, InventorySlotPacket};
    use geyserite_protocol_java::data::{DataComponentValue, DataComponents, Equippable};

    use super::*;
    use crate::inventory::updater::container_id;
    use crate::inventory::InventoryHolderRef;
    use crate::util::nbt_map::NbtMapExt;

    /// A diamond chestplate (528 uses) that glides
    fn glider(session: &GeyserSession, slot: EquipmentSlot, damage: i32) -> GeyserItemStack {
        let id = session.item_mappings().get_by_identifier("minecraft:diamond_chestplate").unwrap().java_id;
        let mut item = GeyserItemStack::new(id, 1);
        let equippable = item.component(DataComponentType::Equippable).map(std::borrow::Cow::into_owned);
        let Some(DataComponentValue::Equippable(equippable)) = equippable else {
            panic!("a chestplate can be worn")
        };
        let equippable = Equippable { slot, ..*equippable };
        let mut components = DataComponents::new();
        components.put(DataComponentType::Glider, DataComponentValue::Unit);
        components.put(DataComponentType::Equippable, DataComponentValue::Equippable(Box::new(equippable)));
        components.put(DataComponentType::Damage, DataComponentValue::Int(damage));
        *item.components_mut() = components;
        item
    }

    #[tokio::test]
    async fn gliders_in_the_chest_slot_are_an_elytra() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let elytra = session.item_mappings().get_bedrock_definition("minecraft:elytra").unwrap();
        // The definition and damage in the chest slot, from both ways to update it
        let chest = |item| {
            session.player_inventory_mut().set_item(6, item);
            InventoryHolderRef::Player.update_slot(&session, 6);
            let slot = session.take_sent::<InventorySlotPacket>().pop().unwrap();
            InventoryHolderRef::Player.update_inventory(&session);
            let contents = session.take_sent::<InventoryContentPacket>();
            let armor = contents.iter().find(|it| it.container_id == container_id::ARMOR).unwrap();
            let shown = |item: &ItemData| {
                let tag = nbtx::from_le_bytes(&mut item.nbt_data.as_slice());
                let Ok(nbtx::Value::Compound(tag)) = tag else { panic!("the damage is missing") };
                (item.runtime_id == elytra, tag.int("Damage"))
            };
            assert_eq!(shown(&slot.item), shown(&armor.contents[1]));
            shown(&slot.item)
        };

        assert_eq!(chest(glider(&session, EquipmentSlot::Chestplate, 264)), (true, 216));
        assert_eq!(chest(glider(&session, EquipmentSlot::Chestplate, 528)), (true, 431), "never broken");
        // Bedrock doesn't glide with other slots
        assert_eq!(chest(glider(&session, EquipmentSlot::Helmet, 264)), (false, 264));
    }
}
