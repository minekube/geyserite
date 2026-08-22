//! Inventory updater implementations
//!
//! Ported from: org/geysermc/geyser/inventory/updater/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/updater

pub mod anvil_inventory_updater;
pub mod inventory_updater;
pub mod ui_inventory_updater;

pub use inventory_updater::{DefaultInventoryUpdater, InventoryUpdater};
pub use ui_inventory_updater::{UIInventoryUpdater, INSTANCE as UI_INVENTORY_UPDATER};
