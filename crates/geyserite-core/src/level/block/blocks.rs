//! Block registry
//!
//! Ported from: org/geysermc/geyser/level/block/Blocks.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/Blocks.java
//!
//! This module provides the block registry infrastructure. The full block list (1166+ blocks)
//! is populated during registry initialization via BlockRegistries::java_blocks().
//!
//! Individual block constants (e.g., AIR, STONE) can be added as lazy statics that
//! reference the registry once the initialization order is properly established.

use std::collections::HashMap;
use std::sync::RwLock;
use once_cell::sync::Lazy;

use super::types::Block;

/// Global block registry - maps block identifier to Block
///
/// The registry is populated during startup via BlockRegistries initialization.
/// Use `get_block()` to safely access blocks by identifier.
pub static BLOCKS: Lazy<RwLock<HashMap<String, Block>>> = Lazy::new(|| {
    RwLock::new(HashMap::new())
});

/// Get a block by identifier
///
/// Returns a clone of the block if found, None otherwise.
pub fn get_block(identifier: &str) -> Option<Block> {
    BLOCKS.read().ok()?.get(identifier).cloned()
}

/// Register a block in the registry
///
/// This is called during initialization to populate the block registry.
/// The block's java_identifier is used as the key.
pub fn register_block(block: Block) {
    if let Ok(mut registry) = BLOCKS.write() {
        registry.insert(block.java_identifier.clone(), block);
    }
}

/// Clear the block registry
///
/// Used during reload or testing.
pub fn clear_blocks() {
    if let Ok(mut registry) = BLOCKS.write() {
        registry.clear();
    }
}

/// Get the number of registered blocks
pub fn block_count() -> usize {
    BLOCKS.read().map(|r| r.len()).unwrap_or(0)
}
