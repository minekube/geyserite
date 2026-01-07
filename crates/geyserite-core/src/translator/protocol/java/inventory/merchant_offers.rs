//! Java merchant offers translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/inventory/JavaMerchantOffersTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/inventory/JavaMerchantOffersTranslator.java
//!
//! Handles villager trade offers from the Java server.
//! Converts Java trade format to Bedrock UpdateTradePacket.

use std::collections::HashMap;

use bedrock_protocol_rs::packet::{TradeContainerType, UpdateTradePacket};
use valence_nbt::{Compound, List, Value as NbtValue};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Item cost with optional component matching
#[derive(Debug, Clone)]
pub struct VillagerItemCost {
    /// Item ID
    pub item_id: i32,
    /// Item count
    pub count: i32,
    /// Optional components for matching
    pub components: HashMap<String, String>,
}

/// A villager trade offer
#[derive(Debug, Clone)]
pub struct VillagerTrade {
    /// First input item cost
    pub item_cost_a: Option<VillagerItemCost>,
    /// Second input item cost (optional)
    pub item_cost_b: Option<VillagerItemCost>,
    /// Output item
    pub result: TradeItemStack,
    /// Number of times this trade has been used
    pub uses: i32,
    /// Maximum number of uses before restock
    pub max_uses: i32,
    /// Experience given to player on trade
    pub xp: i32,
    /// Price multiplier for demand
    pub price_multiplier: f32,
    /// Special price difference (from hero of the village, etc.)
    pub special_price_diff: i32,
    /// Current demand level
    pub demand: i32,
    /// Whether the trade is out of stock
    pub out_of_stock: bool,
}

/// Item stack for trade results
#[derive(Debug, Clone)]
pub struct TradeItemStack {
    /// Item ID
    pub item_id: i32,
    /// Item count
    pub count: i32,
    /// NBT data
    pub nbt: Option<HashMap<String, String>>,
}

/// Java merchant offers packet
#[derive(Debug, Clone)]
pub struct ClientboundMerchantOffersPacket {
    /// Container ID for the trading window
    pub container_id: i32,
    /// List of trade offers
    pub offers: Vec<VillagerTrade>,
    /// Villager level (1-5)
    pub villager_level: i32,
    /// Villager experience
    pub villager_xp: i32,
    /// Whether to show progress bar (false for wandering trader)
    pub show_progress: bool,
    /// Whether the villager can restock
    pub can_restock: bool,
}

/// Translator for Java merchant offers packets
pub struct JavaMerchantOffersTranslator;

impl PacketTranslator<ClientboundMerchantOffersPacket> for JavaMerchantOffersTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundMerchantOffersPacket) {
        // For now, we build the trade packet even without full inventory validation
        // TODO: Proper inventory holder check when MerchantContainer is implemented

        tracing::debug!(
            "Received {} trade offers for villager level {}",
            packet.offers.len(),
            packet.villager_level
        );

        // Calculate trade tier (0-indexed, -1 crashes client)
        let trade_tier = if packet.villager_level > 0 {
            packet.villager_level - 1
        } else {
            0
        };

        // Max trade tier: 4 for regular villagers, 0 for wandering traders
        let max_trade_tier = if packet.show_progress { 4 } else { 0 };

        // TODO: Update villager entity metadata when entity tracking is implemented:
        //   - TRADE_TIER (trade_tier)
        //   - MAX_TRADE_TIER (max_trade_tier)
        //   - TRADE_EXPERIENCE (villager_xp)

        // Build trade recipes as NBT
        let add_extra_trade = packet.show_progress && packet.villager_level < 5;
        let mut recipes: Vec<nbtx::Value> = Vec::with_capacity(
            if add_extra_trade {
                packet.offers.len() + 1
            } else {
                packet.offers.len()
            },
        );

        for (i, trade) in packet.offers.iter().enumerate() {
            let mut recipe = HashMap::new();

            // Trade identification
            recipe.insert("netId".to_string(), nbtx::Value::Int((i + 1) as i32));

            // Max uses (0 if out of stock to grey out the trade)
            recipe.insert(
                "maxUses".to_string(),
                nbtx::Value::Int(if trade.out_of_stock { 0 } else { trade.max_uses }),
            );

            // Experience rewarded to villager
            recipe.insert("traderExp".to_string(), nbtx::Value::Int(trade.xp));

            // Price multipliers for demand-based pricing
            recipe.insert(
                "priceMultiplierA".to_string(),
                nbtx::Value::Float(trade.price_multiplier),
            );
            recipe.insert("priceMultiplierB".to_string(), nbtx::Value::Float(0.0));

            // Output item (sell slot)
            recipe.insert("sell".to_string(), build_item_tag(session, &trade.result));

            // Original buy counts before price adjustments
            let buy_count_a = trade
                .item_cost_a
                .as_ref()
                .map(|c| c.count.max(0))
                .unwrap_or(0);
            let buy_count_b = trade
                .item_cost_b
                .as_ref()
                .map(|c| c.count.max(0))
                .unwrap_or(0);
            recipe.insert("buyCountA".to_string(), nbtx::Value::Int(buy_count_a));
            recipe.insert("buyCountB".to_string(), nbtx::Value::Int(buy_count_b));

            // Demand (seems to have no visual effect but sent anyway)
            recipe.insert("demand".to_string(), nbtx::Value::Int(trade.demand));

            // Tier for this trade
            recipe.insert("tier".to_string(), nbtx::Value::Int(trade_tier));

            // Input items with price adjustments applied
            // Bedrock expects all price adjustments to be applied to the item's count
            recipe.insert(
                "buyA".to_string(),
                build_buy_item_tag(
                    session,
                    trade.item_cost_a.as_ref(),
                    trade.special_price_diff,
                    trade.demand,
                    trade.price_multiplier,
                ),
            );
            recipe.insert("buyB".to_string(), build_buy_item_tag(session, trade.item_cost_b.as_ref(), 0, 0, 0.0));

            // Current uses
            recipe.insert("uses".to_string(), nbtx::Value::Int(trade.uses));

            // Reward XP to player
            recipe.insert("rewardExp".to_string(), nbtx::Value::Byte(1));

            recipes.push(nbtx::Value::Compound(recipe));
        }

        // Hidden trade to fix visual experience bug for villagers level < 5
        if add_extra_trade {
            let mut hidden = HashMap::new();
            hidden.insert("maxUses".to_string(), nbtx::Value::Int(0));
            hidden.insert("traderExp".to_string(), nbtx::Value::Int(0));
            hidden.insert("priceMultiplierA".to_string(), nbtx::Value::Float(0.0));
            hidden.insert("priceMultiplierB".to_string(), nbtx::Value::Float(0.0));
            hidden.insert("buyCountA".to_string(), nbtx::Value::Int(0));
            hidden.insert("buyCountB".to_string(), nbtx::Value::Int(0));
            hidden.insert("demand".to_string(), nbtx::Value::Int(0));
            hidden.insert("tier".to_string(), nbtx::Value::Int(5)); // Beyond max tier
            hidden.insert("uses".to_string(), nbtx::Value::Int(0));
            hidden.insert("rewardExp".to_string(), nbtx::Value::Byte(0));
            recipes.push(nbtx::Value::Compound(hidden));
        }

        // Build experience tier requirements
        let exp_tags: Vec<nbtx::Value> = vec![
            nbtx::Value::Compound({
                let mut m = HashMap::new();
                m.insert("0".to_string(), nbtx::Value::Int(0));
                m
            }),
            nbtx::Value::Compound({
                let mut m = HashMap::new();
                m.insert("1".to_string(), nbtx::Value::Int(10));
                m
            }),
            nbtx::Value::Compound({
                let mut m = HashMap::new();
                m.insert("2".to_string(), nbtx::Value::Int(70));
                m
            }),
            nbtx::Value::Compound({
                let mut m = HashMap::new();
                m.insert("3".to_string(), nbtx::Value::Int(150));
                m
            }),
            nbtx::Value::Compound({
                let mut m = HashMap::new();
                m.insert("4".to_string(), nbtx::Value::Int(250));
                m
            }),
        ];

        // Build root NBT compound
        let mut data_tags = HashMap::new();
        data_tags.insert("Recipes".to_string(), nbtx::Value::List(recipes));
        data_tags.insert("TierExpRequirements".to_string(), nbtx::Value::List(exp_tags));

        // Serialize NBT to bytes
        let root_nbt = nbtx::Value::Compound(data_tags);
        let offers_bytes = match nbtx::to_net_bytes(&root_nbt) {
            Ok(bytes) => bytes,
            Err(e) => {
                tracing::error!("Failed to serialize trade NBT: {}", e);
                return;
            }
        };

        // Get entity IDs
        let player_id = session.player_entity().geyser_id() as i64;

        // Get trader entity ID and title from the open inventory
        let (trader_id, title) = {
            let open_inv = session.open_inventory();
            if let Some(ref holder) = *open_inv {
                let inv = holder.inventory();
                (inv.holder_id(), inv.title().to_string())
            } else {
                (0i64, String::new())
            }
        };

        // Build and send UpdateTradePacket
        let mut update_trade = UpdateTradePacket::with_trader(
            packet.container_id as i8,
            trader_id,
            player_id,
            &title,
        );
        update_trade.container_type = TradeContainerType::Trading;
        update_trade.trade_tier = trade_tier;
        update_trade.new_trading_ui = true;
        update_trade.using_economy_trade = true;
        update_trade.offers = offers_bytes;

        session.send_packet(&update_trade);

        tracing::debug!(
            "Sent UpdateTradePacket with {} trades, tier={}, max_tier={}",
            packet.offers.len(),
            trade_tier,
            max_trade_tier
        );
    }
}

/// Build NBT tag for an item stack
///
/// `session` is used to look up item mappings for the proper Bedrock identifier.
fn build_item_tag(session: &GeyserSession, item: &TradeItemStack) -> nbtx::Value {
    if item.item_id <= 0 || item.count <= 0 {
        return nbtx::Value::Compound(HashMap::new()); // Empty compound for air
    }

    let mut tag = HashMap::new();
    tag.insert("Count".to_string(), nbtx::Value::Byte(item.count as i8));
    tag.insert("Damage".to_string(), nbtx::Value::Short(0));

    // Get bedrock identifier from item mappings
    let bedrock_identifier = session
        .item_mappings()
        .get_mapping(item.item_id)
        .map(|m| m.bedrock_identifier.clone())
        .unwrap_or_else(|| format!("minecraft:air"));

    tag.insert("Name".to_string(), nbtx::Value::String(bedrock_identifier));

    nbtx::Value::Compound(tag)
}

/// Build NBT tag for a buy item with price adjustments
///
/// `session` is used to look up item mappings for the proper Bedrock identifier.
fn build_buy_item_tag(
    session: &GeyserSession,
    cost: Option<&VillagerItemCost>,
    special_price: i32,
    demand: i32,
    price_multiplier: f32,
) -> nbtx::Value {
    let Some(cost) = cost else {
        return nbtx::Value::Compound(HashMap::new()); // Empty compound for no item
    };

    if cost.item_id <= 0 || cost.count <= 0 {
        return nbtx::Value::Compound(HashMap::new());
    }

    // Apply price adjustments
    // count = base_count + floor(base_count * demand * price_multiplier) + special_price
    let demand_adjustment = ((cost.count as f32) * (demand as f32) * price_multiplier).floor() as i32;
    let adjusted_count = cost.count + demand_adjustment.max(0) + special_price;
    // Clamp to valid range (1 to 64, typical max stack)
    let final_count = adjusted_count.clamp(1, 64);

    let mut tag = HashMap::new();
    tag.insert("Count".to_string(), nbtx::Value::Byte(final_count as i8));
    tag.insert("Damage".to_string(), nbtx::Value::Short(0));

    // Get bedrock identifier from item mappings
    let bedrock_identifier = session
        .item_mappings()
        .get_mapping(cost.item_id)
        .map(|m| m.bedrock_identifier.clone())
        .unwrap_or_else(|| format!("minecraft:air"));

    tag.insert("Name".to_string(), nbtx::Value::String(bedrock_identifier));

    nbtx::Value::Compound(tag)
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
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundMerchantOffersPacket {
            container_id: 1,
            offers: vec![],
            villager_level: 1,
            villager_xp: 0,
            show_progress: true,
            can_restock: true,
        };
        assert_eq!(packet.villager_level, 1);
    }

    #[test]
    fn test_wandering_trader() {
        let packet = ClientboundMerchantOffersPacket {
            container_id: 1,
            offers: vec![],
            villager_level: 1,
            villager_xp: 0,
            show_progress: false, // Wandering traders don't show progress
            can_restock: false,
        };
        assert!(!packet.show_progress);
    }
}
