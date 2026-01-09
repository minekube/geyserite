//! Inventory holder types
//!
//! Ported from: org/geysermc/geyser/inventory/holder/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/inventory/holder

pub mod block;
mod inventory_holder;

pub use block::{BlockInventoryHolder, ContainerType as HolderContainerType, HolderPosition, InventoryHolderTrait};
pub use inventory_holder::InventoryHolder;
