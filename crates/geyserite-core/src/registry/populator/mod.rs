//! Registry populator modules
//!
//! Ported from: org/geysermc/geyser/registry/populator/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/populator
//!
//! These modules load registry data from resource files (NBT, JSON).

pub mod block;
pub mod item;

pub use block::{BlockRegistryPopulator, Stage};
pub use item::{populate_item_mappings, ItemMappingsBuilder};
