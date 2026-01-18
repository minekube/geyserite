//! Item registry
//!
//! Ported from: org/geysermc/geyser/item/Items.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/Items.java
//!
//! NOTE: This is a stub registry. Full item definitions can be generated
//! when proper registry infrastructure is in place.
//!
//! For now, this module provides the registry interface without the full item list.

use std::collections::HashMap;
use once_cell::sync::Lazy;

/// Global item registry
/// TODO: Populate with full item definitions when registry infrastructure is ready
pub static ITEMS: Lazy<HashMap<String, ItemDefinition>> = Lazy::new(|| {
    HashMap::new()
});

/// Item definition placeholder
/// TODO: Replace with proper Item type from types module
#[derive(Debug, Clone)]
pub struct ItemDefinition {
    pub identifier: String,
    pub java_id: Option<i32>,
}

impl ItemDefinition {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            java_id: None,
        }
    }
}

/// Get an item by identifier
pub fn get_item(identifier: &str) -> Option<&ItemDefinition> {
    ITEMS.get(identifier)
}

/// Register an item (used during initialization)
pub fn register_item(_item: ItemDefinition) {
    // TODO: Implement proper registration when we have mutable registry
}

// Item constants (stub implementations)
// TODO: Port full item registry from Items.java when type system is complete
pub static BARRIER: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("barrier"));
pub static COMPASS: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("compass"));
pub static GLASS_BOTTLE: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("glass_bottle"));
pub static MILK_BUCKET: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("milk_bucket"));
pub static POWDER_SNOW_BUCKET: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("powder_snow_bucket"));
pub static TOTEM_OF_UNDYING: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("totem_of_undying"));
pub static NETHERITE_UPGRADE_SMITHING_TEMPLATE: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("netherite_upgrade_smithing_template"));
pub static WHEAT: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("wheat"));
pub static WRITABLE_BOOK: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("writable_book"));
pub static WRITTEN_BOOK: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("written_book"));

// Potion brewing ingredients
pub static NETHER_WART: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("nether_wart"));
pub static REDSTONE: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("redstone"));
pub static GLOWSTONE_DUST: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("glowstone_dust"));
pub static FERMENTED_SPIDER_EYE: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("fermented_spider_eye"));
pub static GUNPOWDER: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("gunpowder"));
pub static DRAGON_BREATH: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("dragon_breath"));
pub static SUGAR: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("sugar"));
pub static RABBIT_FOOT: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("rabbit_foot"));
pub static GLISTERING_MELON_SLICE: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("glistering_melon_slice"));
pub static SPIDER_EYE: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("spider_eye"));
pub static PUFFERFISH: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("pufferfish"));
pub static MAGMA_CREAM: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("magma_cream"));
pub static GOLDEN_CARROT: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("golden_carrot"));
pub static BLAZE_POWDER: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("blaze_powder"));
pub static TURTLE_HELMET: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("turtle_helmet"));
pub static PHANTOM_MEMBRANE: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("phantom_membrane"));
pub static GHAST_TEAR: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("ghast_tear"));

// Other items
pub static STONE: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("stone"));
pub static SLIME_BLOCK: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("slime_block"));
pub static COBWEB: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("cobweb"));
pub static BREEZE_ROD: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("breeze_rod"));
pub static POTION: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("potion"));
pub static SPLASH_POTION: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("splash_potion"));
pub static LINGERING_POTION: Lazy<ItemDefinition> = Lazy::new(|| ItemDefinition::new("lingering_potion"));
