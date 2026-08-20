//! Chest inventory translators
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest
//!
//! # Not currently wired into the live `InventoryTranslatorRegistry`
//!
//! Both [`SingleChestInventoryTranslator`] and [`DoubleChestInventoryTranslator`] are complete,
//! unit-tested ports of their real-block-reuse logic, but neither is constructed or registered
//! anywhere outside their own unit tests. `translator/inventory/mod.rs::init_registry()`
//! registers `Generic9x1..Generic9x6` (which is what chests, barrels, and ender chests actually
//! resolve to) to `translator::inventory::base::BlockInventoryTranslator` instead, which always
//! spawns a fake/virtual holder block and has no real-block-reuse logic at all. Concretely: as
//! of this writing, every chest/barrel/ender-chest a Bedrock player opens in Geyserite spawns a
//! floating fake block instead of reusing the block they actually clicked. See the "Not
//! currently wired..." doc section on each translator struct for what fixing this requires;
//! both `translator/inventory/mod.rs` and `translator/inventory/base.rs` are the files that
//! need to change, and were out of scope for the pass that wrote this note.

pub mod double_chest_inventory_translator;
pub mod single_chest_inventory_translator;

pub use double_chest_inventory_translator::DoubleChestInventoryTranslator;
pub use single_chest_inventory_translator::SingleChestInventoryTranslator;
