//! Item system
//!
//! Ported from: org/geysermc/geyser/item/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item
//!
//! Also includes:
//! - org/geysermc/geyser/item/enchantment/EnchantmentComponent.java
//!
//! Contains item type definitions and translation utilities.

pub mod builder;
pub mod components;
pub mod custom;
pub mod custom_mapping_data;
pub mod custom_v2;
pub mod custom_v2_predicates;
pub mod enchantment;
pub mod enchantment_component;
pub mod exception;
pub mod geyser_custom_item_data;
pub mod geyser_custom_item_options;
pub mod geyser_non_vanilla_custom_item_data;
pub mod hashing;
pub mod items;
pub mod rarity;
pub mod resolvable_component;
pub mod tooltip_options;
pub mod r#type;
pub mod types;

pub use builder::{BedrockItemBuilder, NbtBuilderValue};
pub use custom::{
    CustomItemData, CustomItemDataBuilder, CustomItemOptions, CustomItemOptionsBuilder,
    CustomRenderOffsets, HandOffsets, RenderOffset,
};
pub use custom_mapping_data::GeyserCustomMappingData;
pub use custom_v2::{GeyserCustomItemDefinition, GeyserCustomItemDefinitionProvider};
pub use custom_v2_predicates::*;
pub use enchantment::Enchantment;
pub use enchantment_component::EnchantmentComponent;
pub use exception::InvalidCustomMappingsFileException;
pub use geyser_custom_item_data::GeyserCustomItemData;
pub use geyser_custom_item_options::GeyserCustomItemOptions;
pub use geyser_non_vanilla_custom_item_data::GeyserNonVanillaCustomItemData;
pub use hashing::{hash_stack, FireworkExplosionShape};
pub use items::{
    all_items, builder, get_by_id, get_by_name, ItemDefinition, AIR, BARRIER, BLAZE_POWDER,
    BREEZE_ROD, COBWEB, COMPASS, DRAGON_BREATH, FERMENTED_SPIDER_EYE, GHAST_TEAR, GLASS_BOTTLE,
    GLISTERING_MELON_SLICE, GLOWSTONE_DUST, GOLDEN_CARROT, GUNPOWDER, ITEMS, LINGERING_POTION,
    MAGMA_CREAM, MILK_BUCKET, NETHER_WART, NETHERITE_UPGRADE_SMITHING_TEMPLATE, PHANTOM_MEMBRANE,
    POTION, POWDER_SNOW_BUCKET, PUFFERFISH, RABBIT_FOOT, REDSTONE, SLIME_BLOCK, SPIDER_EYE,
    SPLASH_POTION, STONE, SUGAR, TOTEM_OF_UNDYING, TURTLE_HELMET, WHEAT, WRITABLE_BOOK, WRITTEN_BOOK,
};
pub use r#type::BedrockRequiresTagItem;
pub use rarity::Rarity;
pub use resolvable_component::{ResolvableComponent, ResolvedComponentValue};
pub use types::{
    ArmorItem, ArmorSlot, ArrowItem, AxolotlBucketItem, BlockItem, BlockToItemMap, BoatItem, Item,
    ItemBuilder, ItemType, TippedArrowItem,
};

// Alias for Java-style access
pub use items as Items;

/// Ported from: `Item.BEDROCK_MAX_STACK_SIZE`. Bedrock rejects item stacks above this count even
/// when the Java item's own max stack size is larger (e.g. shulker boxes clamp Java stacks of 64
/// down when translated).
pub const BEDROCK_MAX_STACK_SIZE: i32 = 64;
