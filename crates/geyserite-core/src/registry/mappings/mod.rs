//! Registry mappings
//!
//! Ported from: org/geysermc/geyser/registry/mappings/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/mappings

pub mod built_in_mappings;
pub mod custom_block_mapping;
pub mod custom_block_state;
pub mod custom_block_state_builder;
mod data_component_reader;
pub mod item_definition_reader;
mod item_predicate_reader;
pub mod mappings_config_reader;
pub mod mappings_reader;
pub mod mappings_type;
pub mod util;
pub mod versions;

// Re-export the proper types
pub use custom_block_mapping::{CustomBlockMapping, CustomBlockStateMapping};
pub use custom_block_state::CustomBlockStateMappingEntry;
pub use custom_block_state_builder::CustomBlockStateBuilderMapping;
pub use mappings_reader::MappingsReader;
pub use mappings_type::MappingsType;
// Use the util version which has GeyserCustomBlockComponents (the proper impl)
pub use util::CustomBlockComponentsMapping;
