//! Registry mappings
//!
//! Ported from: org/geysermc/geyser/registry/mappings/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/mappings

pub mod custom_block_components;
pub mod custom_block_mapping;
pub mod custom_block_state;
pub mod custom_block_state_builder;
pub mod mappings_config_reader;
pub mod util;
pub mod versions;

pub use custom_block_components::CustomBlockComponentsMapping;
pub use custom_block_mapping::{CustomBlockMapping, CustomBlockStateMapping};
pub use custom_block_state::CustomBlockStateMappingEntry;
pub use custom_block_state_builder::CustomBlockStateBuilderMapping;
