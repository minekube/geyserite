//! Java merchant offers translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaMerchantOffersTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaMerchantOffersTranslator.java

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{ContainerType as BedrockContainerType, SetEntityDataPacket, UpdateTradePacket};
use bedrock_protocol_rs::types::{entity_data_id, EntityDataMap, EntityDataValue};
pub use geyserite_protocol_java::packets::ClientboundMerchantOffersPacket;
use geyserite_protocol_java::packets::clientbound::TradeItemCost;
use geyserite_protocol_java::packets::{ItemStackJava, VillagerTradeOffer};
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
        .map(|(index, trade)| trade_tag(session, index, trade, packet.villager_level))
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

fn trade_tag(
    session: &GeyserSession,
    index: usize,
    trade: &VillagerTradeOffer,
    villager_level: i32,
) -> Value {
    let cost = |cost: &TradeItemCost| {
        GeyserItemStack::with_data_components(cost.item_id, cost.count, cost.components.clone())
    };
    let cost_a = cost(&trade.cost_a);
    let cost_b = trade.cost_b.as_ref().map_or(GeyserItemStack::EMPTY, cost);
    let price_a = adjusted_price(
        trade.cost_a.count,
        trade.special_price_diff,
        trade.demand,
        trade.price_multiplier,
        session.max_stack_size(&GeyserItemStack::new(trade.cost_a.item_id, 1)),
    );
    let (uses, max_uses) = trade_uses(trade);
    compound([
        ("netId", Value::Int(index as i32 + 1)),
        ("maxUses", Value::Int(max_uses)),
        ("traderExp", Value::Int(trade.xp)),
        ("priceMultiplierA", Value::Float(trade.price_multiplier)),
        ("priceMultiplierB", Value::Float(0.0)),
        ("sell", result_tag(session, &trade.result)),
        // The buy count before demand and special price adjustments
        ("buyCountA", Value::Int(cost_a.amount().max(0))),
        ("buyCountB", Value::Int(cost_b.amount().max(0))),
        ("demand", Value::Int(trade.demand)),
        // -1 crashes the client
        ("tier", Value::Int((villager_level - 1).max(0))),
        ("buyA", item_tag(session, &cost_a, price_a)),
        ("buyB", item_tag(session, &cost_b, cost_b.amount())),
        ("uses", Value::Int(uses)),
        ("rewardExp", Value::Byte(1)),
    ])
}

/// How often a trade was used and how often it can be. Bedrock treats a negative maximum as
/// unlimited, and shift-clicks or touches compute the difference of both, which overflows for
/// negative uses. So the uses are at least 0, and the maximum moves with them to keep the uses left.
fn trade_uses(trade: &VillagerTradeOffer) -> (i32, i32) {
    let uses = trade.uses.max(0);
    let max_uses = if trade.out_of_stock {
        0
    } else {
        let max_uses = i64::from(trade.max_uses) - i64::from(trade.uses) + i64::from(uses);
        max_uses.clamp(0, i64::from(i32::MAX)) as i32
    };
    (uses, max_uses)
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
    let mut tag = ItemTranslator::item_tag(session, item);
    tag.insert("Count".to_string(), Value::Byte(count as i8));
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
    use geyserite_protocol_java::data::DataComponents;

    use super::*;
    use crate::util::nbt_map::NbtMapExt;

    #[tokio::test]
    async fn the_components_a_villager_wants_are_shown() {
        crate::registry::Registries::load();
        let session = GeyserSession::for_test().await;
        let id = |name| session.item_mappings().get_by_identifier(name).unwrap().java_id;
        let mut components = DataComponents::new();
        components.set_custom_name("Tax".to_string());
        // Only the item itself decides how much fits into the slot
        components.put(
            geyserite_protocol_java::data::DataComponentType::MaxStackSize,
            geyserite_protocol_java::data::DataComponentValue::Int(99),
        );
        let trade = VillagerTradeOffer {
            cost_a: TradeItemCost { item_id: id("minecraft:emerald"), count: 60, components },
            result: ItemStackJava {
                item_id: id("minecraft:bread"),
                count: 6,
                data_components: DataComponents::new(),
            },
            cost_b: Some(TradeItemCost {
                item_id: id("minecraft:stick"),
                count: 2,
                components: DataComponents::new(),
            }),
            out_of_stock: false,
            uses: 1,
            max_uses: 12,
            xp: 2,
            special_price_diff: 10,
            price_multiplier: 0.05,
            demand: 0,
        };

        let uses = |uses, max_uses, out_of_stock| {
            trade_uses(&VillagerTradeOffer { uses, max_uses, out_of_stock, ..trade.clone() })
        };
        assert_eq!(uses(1, 12, false), (1, 12));
        assert_eq!(uses(12, 12, true), (12, 0));
        assert_eq!(uses(-5, 12, false), (0, 17), "17 uses are left");
        assert_eq!(uses(i32::MIN, i32::MAX, false), (0, i32::MAX), "no overflow");
        assert_eq!(uses(0, -1, false), (0, 0), "negative would be unlimited");

        let Value::Compound(tag) = trade_tag(&session, 0, &trade, 1) else { panic!() };
        let cost = tag.compound("buyA").unwrap();
        assert_eq!(cost.string("Name"), "minecraft:emerald");
        assert_eq!(cost.int("Count"), 64);
        let display = cost.compound("tag").and_then(|tag| tag.compound("display")).unwrap();
        assert!(display.string("Name").contains("Tax"));
        assert_eq!(tag.int("buyCountA"), 60);

        let cost = tag.compound("buyB").unwrap();
        assert_eq!(cost.string("Name"), "minecraft:stick");
        assert!(!cost.contains_key("tag"));
    }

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
