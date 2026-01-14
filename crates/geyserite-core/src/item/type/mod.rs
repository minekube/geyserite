//! Item type traits and markers
//!
//! Ported from: org/geysermc/geyser/item/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/type

pub mod bedrock_requires_tag_item;
pub mod fishing_rod_item;

pub use bedrock_requires_tag_item::BedrockRequiresTagItem;
pub use fishing_rod_item::FishingRodItem;
