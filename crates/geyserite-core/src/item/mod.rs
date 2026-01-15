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
pub mod custom;
pub mod custom_mapping_data;
pub mod enchantment;
pub mod enchantment_component;
pub mod exception;
pub mod geyser_custom_item_data;
pub mod geyser_custom_item_options;
pub mod geyser_non_vanilla_custom_item_data;
pub mod hashing;
pub mod items;
pub mod rarity;
pub mod tooltip_options;
pub mod r#type;
pub mod types;

pub use builder::{BedrockItemBuilder, NbtBuilderValue};
pub use custom::{
    CustomItemData, CustomItemDataBuilder, CustomItemOptions, CustomItemOptionsBuilder,
    CustomRenderOffsets, HandOffsets, RenderOffset,
};
pub use custom_mapping_data::GeyserCustomMappingData;
pub use enchantment::Enchantment;
pub use enchantment_component::EnchantmentComponent;
pub use exception::InvalidCustomMappingsFileException;
pub use geyser_custom_item_data::GeyserCustomItemData;
pub use geyser_custom_item_options::GeyserCustomItemOptions;
pub use geyser_non_vanilla_custom_item_data::GeyserNonVanillaCustomItemData;
pub use hashing::FireworkExplosionShape;
pub use items::{ItemDefinition, ITEMS};
pub use r#type::BedrockRequiresTagItem;
pub use rarity::Rarity;
pub use types::{
    ArmorItem, ArmorSlot, ArrowItem, AxolotlBucketItem, BlockItem, BlockToItemMap, BoatItem, Item,
    ItemBuilder, ItemType, TippedArrowItem,
};

// Alias for Java-style access
pub use items as Items;
