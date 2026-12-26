//! Villagers and wandering traders
//!
//! Ported from: org/geysermc/geyser/translator/inventory/MerchantInventoryTranslator.java
//! Ported from: org/geysermc/geyser/inventory/MerchantContainer.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/inventory/MerchantInventoryTranslator.java

use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    AddEntityPacket, EntityLinkData, EntityLinkType, ItemStackRequest, ItemStackRequestAction,
    RemoveEntityPacket, SetEntityDataPacket, SetEntityLinkPacket,
};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataMap, EntityDataValue};

use super::base::{InventoryTranslator, Outcome, SlotTranslator};
use super::block::named_slots;
use super::request::Rejected;
use crate::inventory::updater::Updater;
use crate::inventory::ContainerSlotType::{Trade2Ingredient1, Trade2Ingredient2, Trade2Result};
use crate::inventory::{
    BedrockContainerSlot, ContainerType, InventoryHolder, InventoryHolderRef, SlotType,
};
use crate::session::GeyserSession;
use crate::util::inventory_utils;

const RESULT: i32 = 2;

pub struct MerchantTranslator {
    slots: Vec<BedrockContainerSlot>,
}

pub fn translator() -> MerchantTranslator {
    let slots = named_slots([(Trade2Ingredient1, 4), (Trade2Ingredient2, 5), (Trade2Result, 50)]);
    MerchantTranslator { slots }
}

impl SlotTranslator for MerchantTranslator {
    fn size(&self) -> i32 {
        self.slots.len() as i32
    }

    fn own_slots(&self) -> &[BedrockContainerSlot] {
        &self.slots
    }

    fn output_slot(&self) -> Option<i32> {
        Some(RESULT)
    }

    fn slot_type(&self, slot: i32) -> SlotType {
        if slot == RESULT {
            SlotType::Output
        } else {
            SlotType::Normal
        }
    }
}

impl InventoryTranslator for MerchantTranslator {
    fn updater(&self) -> Updater {
        Updater::Ui
    }

    /// The client trades with an entity, so it gets an invisible villager of its own
    fn prepare_inventory(&self, session: &GeyserSession, holder: &InventoryHolder) -> bool {
        if holder.inventory().holder_id() != -1 {
            return true;
        }
        let player = session.player_entity();
        let villager = session.entity_cache().read().next_entity_id();
        let position = player.base().position();

        let mut packet = AddEntityPacket::new(villager as i64, villager, "minecraft:villager_v2")
            .with_position(position.x, position.y - 3.0, position.z);
        packet.metadata.set(entity_data_id::AIR_SUPPLY, EntityDataValue::Short(300));
        for size in [entity_data_id::SCALE, entity_data_id::WIDTH, entity_data_id::HEIGHT] {
            packet.metadata.set(size, EntityDataValue::Float(0.0));
        }
        session.send_packet(&packet);

        let mut link = EntityLinkData::new(
            player.base().geyser_id() as i64,
            villager as i64,
            EntityLinkType::Passenger,
        );
        link.immediate = true;
        session.send_packet(&SetEntityLinkPacket { entity_link: link });

        holder.inventory_mut().set_holder_id(villager as i64);
        true
    }

    fn open_inventory(&self, _: &GeyserSession, _: &InventoryHolder) {
        // As in Java, the packet with the trades opens it
    }

    fn close_inventory(&self, session: &GeyserSession, holder: &InventoryHolder, _: bool) {
        let villager = holder.inventory().holder_id();
        if villager != -1 {
            session.send_packet(&RemoveEntityPacket::new(villager));
        }
    }

    fn translate_special_request(
        &self,
        session: &GeyserSession,
        holder: &Arc<InventoryHolder>,
        request: &ItemStackRequest,
    ) -> Option<Outcome> {
        match request.actions.first() {
            Some(
                ItemStackRequestAction::CraftRecipe { recipe_network_id, .. }
                | ItemStackRequestAction::CraftRecipeAuto { recipe_network_id, .. },
            ) => {
                // We set the net id of the trades to their index + 1
                let trade = *recipe_network_id as i32 - 1;
                Some(handle_trade(session, holder, request, trade))
            }
            _ => None,
        }
    }
}

fn handle_trade(
    session: &GeyserSession,
    holder: &Arc<InventoryHolder>,
    request: &ItemStackRequest,
    trade: i32,
) -> Outcome {
    session.send_select_trade(trade);

    let window = InventoryHolderRef::Container(holder.clone());
    if session.emulate_post_1_13_logic() {
        select_trade(session, holder, trade);
        return session.carry_out_request(&window, &request.actions);
    }

    // 1.13 servers put the ingredients into their slots only after this packet
    let actions = request.actions.clone();
    session.schedule_in_event_loop(std::time::Duration::from_millis(100), move |session| {
        let merchant = session
            .open_inventory()
            .filter(|open| open.inventory().container_type() == Some(ContainerType::Merchant));
        if let Some(merchant) = merchant {
            select_trade(&session, &merchant, trade);
            // Whether it works or not, the client gets all items again
            let _ = session.carry_out_request(&window, &actions);
            window.update_inventory(&session);
            inventory_utils::update_cursor(&session);
        }
    });
    Err(Rejected::Invalid)
}

/// Java only sends the result once the trade is done.
///
/// Ported from: `MerchantContainer.onTradeSelected`
pub fn select_trade(session: &GeyserSession, holder: &InventoryHolder, index: i32) {
    let selected = {
        let mut inventory = holder.inventory_mut();
        let villager = inventory.holder_id();
        let merchant = &mut inventory.merchant;
        let trade = usize::try_from(index).ok().and_then(|index| merchant.trades.get(index));
        trade.map(|trade| (trade.result.clone(), trade.xp)).map(|(result, xp)| {
            merchant.trade_experience += xp;
            (result, merchant.trade_experience, villager)
        })
    };
    let Some((result, experience, villager)) = selected else {
        return;
    };
    holder.set_item(session, RESULT, session.item_from_java(&result));

    let mut metadata = EntityDataMap::new();
    metadata.set(entity_data_id::TRADE_EXPERIENCE, EntityDataValue::Int(experience));
    session.send_packet(&SetEntityDataPacket::new(villager as u64).with_metadata(metadata));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::Inventory;

    #[tokio::test]
    async fn the_client_trades_with_a_villager_that_nobody_sees() {
        let session = GeyserSession::for_test().await;
        let holder = InventoryHolder::new(Inventory::new(1, 3, None), Arc::new(translator()));
        assert!(translator().prepare_inventory(&session, &holder));

        let villager = session.take_sent::<AddEntityPacket>().pop().unwrap();
        assert_eq!(holder.inventory().holder_id(), villager.unique_entity_id);
        assert_eq!(villager.identifier, "minecraft:villager_v2");
        let is = |id| villager.metadata.get(id).cloned();
        assert_eq!(is(entity_data_id::SCALE), Some(EntityDataValue::Float(0.0)));
        assert_eq!(is(entity_data_id::AIR_SUPPLY), Some(EntityDataValue::Short(300)));
        let link = session.take_sent::<SetEntityLinkPacket>().pop().unwrap().entity_link;
        assert_eq!((link.to, link.immediate), (villager.unique_entity_id, true));
    }
}
