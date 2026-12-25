//! The enchantment tags of vanilla
//!
//! Ported from: org/geysermc/geyser/session/cache/tags/EnchantmentTag.java

use crate::item::enchantment::Enchantment;
use crate::registry::java::JavaRegistries;

tags! {
    EnchantmentTag: Enchantment, ENCHANTMENT;
    TOOLTIP_ORDER = "tooltip_order",
    EXCLUSIVE_SET_ARMOR = "exclusive_set/armor",
    EXCLUSIVE_SET_BOOTS = "exclusive_set/boots",
    EXCLUSIVE_SET_BOW = "exclusive_set/bow",
    EXCLUSIVE_SET_CROSSBOW = "exclusive_set/crossbow",
    EXCLUSIVE_SET_DAMAGE = "exclusive_set/damage",
    EXCLUSIVE_SET_MINING = "exclusive_set/mining",
    EXCLUSIVE_SET_RIPTIDE = "exclusive_set/riptide",
    TRADEABLE = "tradeable",
    DOUBLE_TRADE_PRICE = "double_trade_price",
    IN_ENCHANTING_TABLE = "in_enchanting_table",
    ON_MOB_SPAWN_EQUIPMENT = "on_mob_spawn_equipment",
    ON_TRADED_EQUIPMENT = "on_traded_equipment",
    ON_RANDOM_LOOT = "on_random_loot",
    CURSE = "curse",
    SMELTS_LOOT = "smelts_loot",
    PREVENTS_BEE_SPAWNS_WHEN_MINING = "prevents_bee_spawns_when_mining",
    PREVENTS_DECORATED_POT_SHATTERING = "prevents_decorated_pot_shattering",
    PREVENTS_ICE_MELTING = "prevents_ice_melting",
    PREVENTS_INFESTED_SPAWNS = "prevents_infested_spawns",
    TREASURE = "treasure",
    NON_TREASURE = "non_treasure",
    TRADES_DESERT_COMMON = "trades/desert_common",
    TRADES_JUNGLE_COMMON = "trades/jungle_common",
    TRADES_PLAINS_COMMON = "trades/plains_common",
    TRADES_SAVANNA_COMMON = "trades/savanna_common",
    TRADES_SNOW_COMMON = "trades/snow_common",
    TRADES_SWAMP_COMMON = "trades/swamp_common",
    TRADES_TAIGA_COMMON = "trades/taiga_common",
}
