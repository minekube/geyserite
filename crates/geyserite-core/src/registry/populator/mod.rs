//! What fills the registries for each version of Bedrock

pub mod block;
mod conversion;
pub mod custom_block_registry_populator;
pub mod custom_content;
pub mod custom_skull;
pub mod custom_item;
mod custom_item_components;
pub mod custom_item_context;
pub mod data_component_registry_populator;
pub mod item;
pub mod item_id_order;
pub mod tag_registry_populator;

pub use block::{BlockRegistryPopulator, Stage};
pub use custom_block_registry_populator::CustomBlockRegistryPopulator;
pub use data_component_registry_populator::DataComponentRegistryPopulator;
pub use item::{
    get_bedrock_item_definitions, populate_item_mappings, populate_item_mappings_by_protocol,
    BedrockItemState, ItemMappingsBuilder,
};
pub use tag_registry_populator::TagRegistryPopulator;
