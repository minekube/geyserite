//! Chest inventory translators
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest

pub mod double_chest_inventory_translator;
pub mod single_chest_inventory_translator;

pub use double_chest_inventory_translator::DoubleChestInventoryTranslator;
pub use single_chest_inventory_translator::SingleChestInventoryTranslator;
