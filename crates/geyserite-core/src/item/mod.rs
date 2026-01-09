//! Item system
//!
//! Ported from: org/geysermc/geyser/item/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item
//!
//! Contains item type definitions and translation utilities.

pub mod builder;
pub mod types;

pub use builder::{BedrockItemBuilder, NbtBuilderValue};
pub use types::{
    ArmorItem, ArmorSlot, ArrowItem, AxolotlBucketItem, BlockItem, BlockToItemMap, BoatItem, Item,
    ItemBuilder, ItemType, TippedArrowItem,
};
