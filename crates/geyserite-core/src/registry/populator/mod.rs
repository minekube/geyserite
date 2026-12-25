//! Registry populator modules
//!
//! Ported from: org/geysermc/geyser/registry/populator/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/populator
//!
//! These modules fill the registries from the files in `resources`.

use std::borrow::Cow;

pub mod block;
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
pub mod packet_registry_populator;
pub mod tag_registry_populator;

pub use block::BlockRegistryPopulator;
pub use custom_block_registry_populator::CustomBlockRegistryPopulator;
pub use data_component_registry_populator::DataComponentRegistryPopulator;
pub use item::{
    get_bedrock_item_definitions, populate_item_mappings_by_protocol, BedrockItemState,
    ItemMappingsBuilder,
};
pub use packet_registry_populator::populate;
pub use tag_registry_populator::TagRegistryPopulator;

/// The palettes of Bedrock and the first protocol version that uses each of them
pub const PALETTES: [(&str, i32); 8] = [
    // Geyser no longer supports the ones before 26.40
    ("26_0", 924),
    ("26_10", 944),
    ("26_20", 975),
    ("26_30", 1001),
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
