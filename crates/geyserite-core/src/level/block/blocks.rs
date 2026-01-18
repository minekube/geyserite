//! Block registry
//!
//! Ported from: org/geysermc/geyser/level/block/Blocks.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/Blocks.java
//!
//! NOTE: This is a stub registry. Full block definitions (1166 blocks) can be generated
//! using tools/convert_blocks.py when proper registry infrastructure is in place.
//!
//! For now, this module provides the registry interface without the full block list.

use std::collections::HashMap;
use once_cell::sync::Lazy;

/// Global block registry
/// TODO: Populate with full block definitions from convert_blocks.py output
pub static BLOCKS: Lazy<HashMap<String, BlockDefinition>> = Lazy::new(|| {
    HashMap::new()
});

/// Block definition placeholder
/// TODO: Replace with proper Block type from types module
#[derive(Debug, Clone)]
pub struct BlockDefinition {
    pub identifier: String,
    pub java_id: Option<i32>,
}

impl BlockDefinition {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            java_id: None,
        }
    }
}

/// Get a block by identifier
pub fn get_block(identifier: &str) -> Option<&BlockDefinition> {
    BLOCKS.get(identifier)
}

/// Register a block (used during initialization)
pub fn register_block(_block: BlockDefinition) {
    // TODO: Implement proper registration when we have mutable registry
}
