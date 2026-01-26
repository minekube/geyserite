//! Registry populator modules
//!
//! Ported from: org/geysermc/geyser/registry/populator/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/populator
//!
//! These modules load registry data from resource files (NBT, JSON).

pub mod block;
pub mod custom_block_registry_populator;
pub mod custom_skull;
pub mod data_component_registry_populator;
pub mod item;
pub mod packet_registry_populator;
pub mod tag_registry_populator;

pub use block::{BlockRegistryPopulator, Stage};
pub use custom_block_registry_populator::CustomBlockRegistryPopulator;
pub use custom_skull::CustomSkullRegistryPopulator;
pub use data_component_registry_populator::DataComponentRegistryPopulator;
pub use item::{populate_item_mappings, get_bedrock_item_definitions, BedrockItemState, ItemMappingsBuilder};
pub use packet_registry_populator::populate;
pub use tag_registry_populator::TagRegistryPopulator;
