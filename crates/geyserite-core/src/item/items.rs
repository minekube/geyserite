//! Item registry
//!
//! Ported from: org/geysermc/geyser/item/Items.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/Items.java
//!
//! Contains item definitions and the item registry.
//! Items are registered in order of their Java IDs.

use once_cell::sync::Lazy;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use super::types::{Item, ItemBuilder};

/// Global item registry - maps Java ID to Item
static ITEM_BY_ID: Lazy<RwLock<HashMap<i32, Arc<Item>>>> = Lazy::new(|| RwLock::new(HashMap::new()));

/// Global item registry - maps identifier to Item
static ITEM_BY_NAME: Lazy<RwLock<HashMap<String, Arc<Item>>>> = Lazy::new(|| RwLock::new(HashMap::new()));

/// Counter for assigning Java IDs
static NEXT_ID: AtomicI32 = AtomicI32::new(0);

/// Register an item and return a reference to it
fn register(item: Item) -> Arc<Item> {
    let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
    item.set_java_id(id);

    let identifier = item.java_identifier.clone();
    let arc = Arc::new(item);

    ITEM_BY_ID.write().insert(id, arc.clone());
    ITEM_BY_NAME.write().insert(identifier, arc.clone());

    arc
}

/// Get an item by Java ID
pub fn get_by_id(id: i32) -> Option<Arc<Item>> {
    ITEM_BY_ID.read().get(&id).cloned()
}

/// Get an item by identifier
pub fn get_by_name(identifier: &str) -> Option<Arc<Item>> {
    ITEM_BY_NAME.read().get(identifier).cloned()
}

/// Get all registered items
pub fn all_items() -> Vec<Arc<Item>> {
    ITEM_BY_ID.read().values().cloned().collect()
}

/// Create a new item builder
pub fn builder() -> ItemBuilder {
    ItemBuilder::new()
}

// ============================================================================
// Item Definitions
// ============================================================================

// These are lazily initialized to ensure proper registration order.
// The Java ID is assigned during registration based on order.

pub static AIR: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:air"))
});

pub static STONE: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:stone"))
});

pub static BARRIER: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:barrier"))
});

pub static COMPASS: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:compass"))
});

pub static GLASS_BOTTLE: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:glass_bottle"))
});

pub static MILK_BUCKET: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:milk_bucket", builder().max_stack_size(1)))
});

pub static POWDER_SNOW_BUCKET: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:powder_snow_bucket", builder().max_stack_size(1)))
});

pub static TOTEM_OF_UNDYING: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:totem_of_undying", builder().max_stack_size(1)))
});

pub static NETHERITE_UPGRADE_SMITHING_TEMPLATE: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:netherite_upgrade_smithing_template"))
});

pub static WHEAT: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:wheat"))
});

pub static WRITABLE_BOOK: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:writable_book", builder().max_stack_size(1)))
});

pub static WRITTEN_BOOK: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:written_book", builder().max_stack_size(16)))
});

// Potion brewing ingredients
pub static NETHER_WART: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:nether_wart"))
});

pub static REDSTONE: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:redstone"))
});

pub static GLOWSTONE_DUST: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:glowstone_dust"))
});

pub static FERMENTED_SPIDER_EYE: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:fermented_spider_eye"))
});

pub static GUNPOWDER: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:gunpowder"))
});

pub static DRAGON_BREATH: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:dragon_breath"))
});

pub static SUGAR: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:sugar"))
});

pub static RABBIT_FOOT: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:rabbit_foot"))
});

pub static GLISTERING_MELON_SLICE: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:glistering_melon_slice"))
});

pub static SPIDER_EYE: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:spider_eye"))
});

pub static PUFFERFISH: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:pufferfish"))
});

pub static MAGMA_CREAM: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:magma_cream"))
});

pub static GOLDEN_CARROT: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:golden_carrot"))
});

pub static BLAZE_POWDER: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:blaze_powder"))
});

pub static TURTLE_HELMET: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:turtle_helmet", builder().max_stack_size(1).max_damage(275)))
});

pub static PHANTOM_MEMBRANE: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:phantom_membrane"))
});

pub static GHAST_TEAR: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:ghast_tear"))
});

// Other items
pub static SLIME_BLOCK: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:slime_block"))
});

pub static COBWEB: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:cobweb"))
});

pub static BREEZE_ROD: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::new("minecraft:breeze_rod"))
});

pub static POTION: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:potion", builder().max_stack_size(1)))
});

pub static SPLASH_POTION: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:splash_potion", builder().max_stack_size(1)))
});

pub static LINGERING_POTION: Lazy<Arc<Item>> = Lazy::new(|| {
    register(Item::with_builder("minecraft:lingering_potion", builder().max_stack_size(1)))
});

// ============================================================================
// Legacy API compatibility
// ============================================================================

/// Legacy item definition type for API compatibility
///
/// This type exists for backward compatibility with code that used the old
/// ItemDefinition placeholder. New code should use `Item` directly.
pub type ItemDefinition = Item;

/// Legacy global items map for API compatibility
///
/// This is a read-only view. Use `get_by_name` instead for new code.
pub static ITEMS: Lazy<HashMap<String, Arc<Item>>> = Lazy::new(|| {
    // Force initialization of all items to populate the registry
    let _ = &*AIR;
    let _ = &*STONE;
    let _ = &*BARRIER;
    let _ = &*COMPASS;
    let _ = &*GLASS_BOTTLE;
    let _ = &*MILK_BUCKET;
    let _ = &*POWDER_SNOW_BUCKET;
    let _ = &*TOTEM_OF_UNDYING;
    let _ = &*NETHERITE_UPGRADE_SMITHING_TEMPLATE;
    let _ = &*WHEAT;
    let _ = &*WRITABLE_BOOK;
    let _ = &*WRITTEN_BOOK;
    let _ = &*NETHER_WART;
    let _ = &*REDSTONE;
    let _ = &*GLOWSTONE_DUST;
    let _ = &*FERMENTED_SPIDER_EYE;
    let _ = &*GUNPOWDER;
    let _ = &*DRAGON_BREATH;
    let _ = &*SUGAR;
    let _ = &*RABBIT_FOOT;
    let _ = &*GLISTERING_MELON_SLICE;
    let _ = &*SPIDER_EYE;
    let _ = &*PUFFERFISH;
    let _ = &*MAGMA_CREAM;
    let _ = &*GOLDEN_CARROT;
    let _ = &*BLAZE_POWDER;
    let _ = &*TURTLE_HELMET;
    let _ = &*PHANTOM_MEMBRANE;
    let _ = &*GHAST_TEAR;
    let _ = &*SLIME_BLOCK;
    let _ = &*COBWEB;
    let _ = &*BREEZE_ROD;
    let _ = &*POTION;
    let _ = &*SPLASH_POTION;
    let _ = &*LINGERING_POTION;

    ITEM_BY_NAME.read().clone()
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_item_registration() {
        // Force initialization
        let stone = &*STONE;
        assert_eq!(stone.java_identifier, "minecraft:stone");
        assert!(stone.java_id().is_some());
    }

    #[test]
    fn test_get_by_name() {
        // Force initialization
        let _ = &*BARRIER;

        let item = get_by_name("minecraft:barrier");
        assert!(item.is_some());
        assert_eq!(item.unwrap().java_identifier, "minecraft:barrier");
    }

    #[test]
    fn test_item_builder_properties() {
        let milk = &*MILK_BUCKET;
        assert_eq!(milk.max_stack_size, 1);
    }

    #[test]
    fn test_potion_stack_size() {
        let potion = &*POTION;
        assert_eq!(potion.max_stack_size, 1);
    }
}
