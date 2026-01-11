//! Marker trait for items that require NBT data in the recipe book
//!
//! Ported from: org/geysermc/geyser/item/type/BedrockRequiresTagItem.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/BedrockRequiresTagItem.java

/// Marker trait indicating whether this item should have its NBT data kept in the recipe book.
///
/// Ported from: org/geysermc/geyser/item/type/BedrockRequiresTagItem.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/item/type/BedrockRequiresTagItem.java
pub trait BedrockRequiresTagItem {}
