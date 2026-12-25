//! Items with a conversion of their own that is needed in more than one place
//!
//! Ported from: org/geysermc/geyser/item/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/item/type
//!
//! What else the item classes of Java override is in `crate::translator::item`:
//! `item_details` (to Bedrock) and `java_item` (to Java).

pub mod armor_item;
pub mod fishing_rod_item;

pub use fishing_rod_item::FishingRodItem;
