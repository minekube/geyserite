//! Chest inventory translators
//!
//! Ported from: org/geysermc/geyser/translator/inventory/chest/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/translator/inventory/chest
//!
//! # Wired into the live `InventoryTranslatorRegistry`
//!
//! Both [`SingleChestInventoryTranslator`] and [`DoubleChestInventoryTranslator`] implement the
//! full `InventoryTranslator` trait and are registered by
//! `translator/inventory/mod.rs::init_registry()` for `ContainerType::Generic9x1`..`Generic9x6`
//! (single chests get `Generic9x1`/`Generic9x2`/`Generic9x3`; double chests get
//! `Generic9x4`/`Generic9x5`/`Generic9x6` - a static, size-based dispatch table matching Java's
//! `InventoryTranslator.java` exactly). Previously this registry instead routed all six
//! container types to `translator::inventory::base::BlockInventoryTranslator`, which always
//! spawned a fake/virtual holder block and had no real-block-reuse logic at all - see git
//! history around the "chest/barrel/ender-chest never reuses the real block" fix for context.

pub mod double_chest_inventory_translator;
pub mod single_chest_inventory_translator;

pub use double_chest_inventory_translator::DoubleChestInventoryTranslator;
pub use single_chest_inventory_translator::SingleChestInventoryTranslator;
