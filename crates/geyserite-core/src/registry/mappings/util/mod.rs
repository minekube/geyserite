//! Mapping utilities

pub mod custom_block_components_mapping;
pub mod node_reader;

// Re-export the local types
pub use custom_block_components_mapping::CustomBlockComponentsMapping;

// Re-export types from parent module for convenience
pub use super::{CustomBlockMapping, CustomBlockStateMapping, CustomBlockStateMappingEntry, CustomBlockStateBuilderMapping};
