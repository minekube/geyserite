//! Mapping utilities

pub mod custom_block_components_mapping;
pub mod custom_block_state_mapping;

// Note: CustomBlockComponentsMappingUtil and CustomBlockStateMappingUtil don't exist
// The files contain CustomBlockComponentsMapping and related types instead

// Re-export types from parent module for convenience
pub use super::{
    CustomBlockComponentsMapping, CustomBlockMapping, CustomBlockStateMappingEntry,
    CustomBlockStateBuilderMapping,
};

// Re-export the local CustomBlockStateMapping (not the parent's)
pub use custom_block_state_mapping::CustomBlockStateMapping;
