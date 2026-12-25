//! Item translation modules
//!
//! Ported from: org/geysermc/geyser/translator/item/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/item

pub mod custom_item_translator;
pub(crate) mod item_details;
pub mod item_name;
pub mod item_translator;
mod java_item;
mod potion_text;

pub use custom_item_translator::CustomItemTranslator;
pub use item_translator::{item_nbt_bytes, BedrockItemData, ItemMappings, ItemTranslator};
