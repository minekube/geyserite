//! What fills the registries for each version of Bedrock
//!
//! No Java counterpart: `BlockRegistryPopulator` and `ItemRegistryPopulator` each have their own list of palettes.

use std::borrow::Cow;

pub mod block;
#[cfg(test)]
mod block_table;
pub mod conversion;
pub mod custom_biome;
pub mod custom_block_registry_populator;
pub mod custom_content;
pub mod custom_skull;
pub mod custom_item;
mod custom_item_components;
pub mod custom_item_context;
pub mod data_component_registry_populator;
pub mod item;
pub mod item_id_order;
pub mod network_nbt;
pub mod tag_registry_populator;

pub use block::BlockRegistryPopulator;
pub use custom_block_registry_populator::CustomBlockRegistryPopulator;
pub use data_component_registry_populator::DataComponentRegistryPopulator;
pub use item::{
    get_bedrock_item_definitions, populate_item_mappings_by_protocol, BedrockItemState,
    ItemMappingsBuilder,
};
pub use tag_registry_populator::TagRegistryPopulator;

/// The palettes of Bedrock and the first protocol version that uses each of them
///
/// Ported from: org/geysermc/geyser/registry/populator/ItemRegistryPopulator.java,
/// org/geysermc/geyser/registry/populator/BlockRegistryPopulator.java
pub const PALETTES: [(&str, i32); 4] = [
    ("26_40", 2168),
    ("26_50", 2193),
    ("26_60", 2225),
    ("26_70", 2259),
];

/// Reads a file, given by its path in the repository
fn read_resource(path: &str) -> Result<Vec<u8>, String> {
    let name = path.strip_prefix("resources/").unwrap_or(path);
    crate::resources::read(name).map(Cow::into_owned).ok_or_else(|| format!("There is no {path}"))
}
