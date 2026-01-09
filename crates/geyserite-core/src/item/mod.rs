//! Item system
//!
//! Ported from: org/geysermc/geyser/item/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item
//!
//! Contains item type definitions and translation utilities.

pub mod builder;
pub mod custom;
pub mod types;

pub use builder::{BedrockItemBuilder, NbtBuilderValue};
pub use custom::{
    CustomItemData, CustomItemDataBuilder, CustomItemOptions, CustomItemOptionsBuilder,
    CustomRenderOffsets, HandOffsets, RenderOffset,
};
pub use types::{
    ArmorItem, ArmorSlot, ArrowItem, AxolotlBucketItem, BlockItem, BlockToItemMap, BoatItem, Item,
    ItemBuilder, ItemType, TippedArrowItem,
};
