//! Inventory updater implementations
//!
//! Ported from: org/geysermc/geyser/inventory/updater/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/updater

pub mod anvil_inventory_updater;
mod inventory_updater;

pub use inventory_updater::{container_id, player_slots, send_player_slots, Updater};
