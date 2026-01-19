//! Mapping utilities

pub mod custom_block_components_mapping;
pub mod custom_block_state_mapping;

// Re-export the local types
pub use custom_block_components_mapping::CustomBlockComponentsMapping;
pub use custom_block_state_mapping::CustomBlockStateMapping;

// Re-export types from parent module for convenience
pub use super::{CustomBlockMapping, CustomBlockStateMappingEntry, CustomBlockStateBuilderMapping};
