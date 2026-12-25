//! Java merchant offers translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaMerchantOffersTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaMerchantOffersTranslator.java

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{ContainerType as BedrockContainerType, SetEntityDataPacket, UpdateTradePacket};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataMap, EntityDataValue};
pub use geyserite_protocol_java::packets::ClientboundMerchantOffersPacket;
use geyserite_protocol_java::packets::ItemStackJava;
use nbtx::Value;

use crate::inventory::{ContainerType, GeyserItemStack, InventoryHolder};
use crate::session::GeyserSession;
use crate::translator::inventory::RequestInfo;
use crate::translator::item::ItemTranslator;
use crate::translator::PacketTranslator;

/// Translator for Java merchant offers packets
pub struct JavaMerchantOffersTranslator;

impl PacketTranslator<ClientboundMerchantOffersPacket> for JavaMerchantOffersTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMerchantOffersPacket) {
        let _turn = session.inventory_turn();
        let Some(holder) = session.open_inventory() else {
            return;
        };
        let is_merchant = {
            let inventory = holder.inventory();
            inventory.container_type() == Some(ContainerType::Merchant)
                && inventory.java_id() == packet.container_id
        };
        if !is_merchant {
            return;
        }

        if holder.is_pending() {
            // The inventory is declared as pending due to previous closing inventory -> leads to
            // an incorrect order of execution. Handled in `open_pending_inventory`
            holder.inventory_mut().merchant.pending_offers = Some(packet);
        } else {
            open_merchant(session, &holder, packet);
        }
    }
}

fn compound<const N: usize>(entries: [(&str, Value); N]) -> Value {
    Value::Compound(entries.into_iter().map(|(name, value)| (name.to_string(), value)).collect())
}

/// Shows the trades, which opens the window.
///
/// Ported from: `JavaMerchantOffersTranslator.openMerchant`
pub fn open_merchant(
    session: &GeyserSession,
    holder: &InventoryHolder,
    packet: ClientboundMerchantOffersPacket,
) {
    let (villager, title) = {
        let inventory = holder.inventory();
        (inventory.holder_id(), inventory.title().to_string())
    };

    // Update the metadata of the fake villager to match with the window information. The level of
    // wandering traders isn't shown
    let (tier, max_tier) =
        if packet.show_progress { (packet.villager_level - 1, 4) } else { (0, 0) };
    let mut metadata = EntityDataMap::new();
    for (id, value) in [
        (entity_data_id::TRADE_TIER, tier),
        (entity_data_id::MAX_TRADE_TIER, max_tier),
        (entity_data_id::TRADE_EXPERIENCE, packet.villager_xp),
    ] {
        metadata.entries.insert(id, EntityDataValue::Int(value));
    }
    session.send_packet(&SetEntityDataPacket::new(villager as u64).with_metadata(metadata));

    let mut recipes: Vec<Value> = packet
        .offers
        .iter()
        .enumerate()
        .map(|(index, trade)| {
            let cost = |cost: &geyserite_protocol_java::packets::clientbound::TradeItemCost| {
                GeyserItemStack::from_item_stack(cost.item_id, cost.count)
            };
            let cost_a = cost(&trade.cost_a);
            let cost_b = trade.cost_b.as_ref().map_or(GeyserItemStack::EMPTY, cost);
            let price_a = adjusted_price(
                trade.cost_a.count,
                trade.special_price_diff,
                trade.demand,
                trade.price_multiplier,
                session.max_stack_size(&cost_a),
            );
            compound([
                ("netId", Value::Int(index as i32 + 1)),
                ("maxUses", Value::Int(if trade.out_of_stock { 0 } else { trade.max_uses })),
                ("traderExp", Value::Int(trade.xp)),
                ("priceMultiplierA", Value::Float(trade.price_multiplier)),
                ("priceMultiplierB", Value::Float(0.0)),
                ("sell", result_tag(session, &trade.result)),
                // The buy count before demand and special price adjustments
                ("buyCountA", Value::Int(cost_a.amount().max(0))),
                ("buyCountB", Value::Int(cost_b.amount().max(0))),
                ("demand", Value::Int(trade.demand)),
                // -1 crashes the client
                ("tier", Value::Int((packet.villager_level - 1).max(0))),
                ("buyA", item_tag(session, &cost_a, price_a)),
                ("buyB", item_tag(session, &cost_b, cost_b.amount())),
                ("uses", Value::Int(trade.uses)),
                ("rewardExp", Value::Byte(1)),
            ])
        })
        .collect();

    // Hidden trade to fix visual experience bug
    if packet.show_progress && packet.villager_level < 5 {
        recipes.push(compound([
            ("maxUses", Value::Int(0)),
            ("traderExp", Value::Int(0)),
            ("priceMultiplierA", Value::Float(0.0)),
            ("priceMultiplierB", Value::Float(0.0)),
            ("buyCountB", Value::Int(0)),
            ("buyCountA", Value::Int(0)),
            ("demand", Value::Int(0)),
            ("tier", Value::Int(5)),
            ("uses", Value::Int(0)),
            ("rewardExp", Value::Byte(0)),
        ]));
    }
    let tiers = [("0", 0), ("1", 10), ("2", 70), ("3", 150), ("4", 250)]
        .map(|(tier, experience)| compound([(tier, Value::Int(experience))]));
    let offers = compound([
        ("Recipes", Value::List(recipes)),
        ("TierExpRequirements", Value::List(tiers.to_vec())),
    ]);
    let offers = match nbtx::to_net_bytes(&offers) {
        Ok(offers) => offers,
        Err(error) => {
            tracing::error!("Failed to serialize trade NBT: {error}");
            return;
        }
    };

    session.send_packet(&UpdateTradePacket {
        container_id: packet.container_id as i8,
        container_type: BedrockContainerType::Trade,
        size: 0,
        trade_tier: packet.villager_level - 1,
        trader_unique_entity_id: villager,
        player_unique_entity_id: session.player_entity().geyser_id() as i64,
        display_name: title,
        new_trading_ui: true,
        using_economy_trade: true,
        offers,
    });

    let mut inventory = holder.inventory_mut();
    inventory.merchant.trade_experience = packet.villager_xp;
    inventory.merchant.trades = packet.offers;
}

/// Bedrock expects all price adjustments to be applied to the item's count
fn adjusted_price(count: i32, special: i32, demand: i32, multiplier: f32, max_stack: i32) -> i32 {
    let from_demand = ((count * demand) as f32 * multiplier).floor().max(0.0) as i32;
    (count + from_demand + special).min(max_stack).max(1)
}

fn result_tag(session: &GeyserSession, result: &ItemStackJava) -> Value {
    let item = session.item_from_java(result);
    item_tag(session, &item, item.amount())
}

fn item_tag(session: &GeyserSession, item: &GeyserItemStack, count: i32) -> Value {
    // Negative item counts appear as air on Java
    if item.is_empty() {
        return Value::Compound(HashMap::new());
    }
    let data = ItemTranslator::translate_to_bedrock(session, item);
    let mut tag = HashMap::from([
        ("Count".to_string(), Value::Byte(count as i8)),
        ("Damage".to_string(), Value::Short(data.damage)),
        ("Name".to_string(), Value::String(data.identifier.clone())),
    ]);
    if let Some(nbt) = data.nbt.as_deref().filter(|nbt| !nbt.is_empty()) {
        match nbtx::from_le_bytes::<Value, _>(&mut &*nbt) {
            Ok(nbt) => {
                tag.insert("tag".to_string(), nbt);
            }
            Err(error) => tracing::warn!("Failed to decode the NBT of a traded item: {error}"),
        }
    }
    Value::Compound(tag)
}

impl JavaMerchantOffersTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaMerchantOffersTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::adjusted_price;

    #[test]
    fn prices_include_demand_and_special_offers() {
        assert_eq!(adjusted_price(10, 0, 0, 0.05, 64), 10);
        assert_eq!(adjusted_price(10, 0, 5, 0.05, 64), 12);
        // Demand never makes it cheaper
        assert_eq!(adjusted_price(10, 0, -20, 0.05, 64), 10);
        assert_eq!(adjusted_price(10, -4, 0, 0.05, 64), 6);
    }

    #[test]
    fn prices_stay_within_a_stack() {
        assert_eq!(adjusted_price(10, -20, 0, 0.05, 64), 1);
        assert_eq!(adjusted_price(60, 0, 100, 0.2, 64), 64);
        assert_eq!(adjusted_price(1, 3, 0, 0.0, 1), 1);
    }
}
