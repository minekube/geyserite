//! Block entity cache
//!
//! Ported from: org/geysermc/geyser/session/cache/ChunkCache.java (block entity storage)
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/ChunkCache.java
//!
//! Stores block entity data that may be needed for later packet handling.
//! This is particularly useful for:
//! - Decorated pots (storing sherds for wobble animations)
//! - Signs (storing text for placement/editing)
//! - Other block entities that need data preserved across packets
//!
//! Note: Java Geyser stores block entity data within GeyserChunkSection.
//! This is a separate Rust cache for cross-packet block entity state.

use std::collections::HashMap;

/// Block position tuple (x, y, z)
pub type BlockPos = (i32, i32, i32);

/// Cache for block entity data
///
/// Stores data about block entities that may be needed across multiple packets.
#[derive(Debug, Default)]
pub struct BlockEntityCache {
    /// Decorated pot sherds by position
    /// Maps position -> list of sherd identifiers (usually 4, one per face)
    decorated_pot_sherds: HashMap<BlockPos, Vec<String>>,
}

impl BlockEntityCache {
    /// Create a new block entity cache
    pub fn new() -> Self {
        Self {
            decorated_pot_sherds: HashMap::new(),
        }
    }

    /// Store decorated pot sherds at a position
    pub fn set_decorated_pot_sherds(&mut self, pos: &BlockPos, sherds: Vec<String>) {
        self.decorated_pot_sherds.insert(*pos, sherds);
    }

    /// Get decorated pot sherds at a position
    pub fn get_decorated_pot_sherds(&self, pos: &BlockPos) -> Option<&Vec<String>> {
        self.decorated_pot_sherds.get(pos)
    }

    /// Remove decorated pot data at a position (when pot is broken)
    pub fn remove_decorated_pot(&mut self, pos: &BlockPos) {
        self.decorated_pot_sherds.remove(pos);
    }

    /// Clear all data in a chunk (when chunk is unloaded)
    pub fn clear_chunk(&mut self, chunk_x: i32, chunk_z: i32) {
        let chunk_min_x = chunk_x << 4;
        let chunk_max_x = chunk_min_x + 16;
        let chunk_min_z = chunk_z << 4;
        let chunk_max_z = chunk_min_z + 16;

        self.decorated_pot_sherds.retain(|(x, _, z), _| {
            !(*x >= chunk_min_x && *x < chunk_max_x && *z >= chunk_min_z && *z < chunk_max_z)
        });
    }

    /// Clear all cached data
    pub fn clear(&mut self) {
        self.decorated_pot_sherds.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decorated_pot_sherds() {
        let mut cache = BlockEntityCache::new();
        let pos = (10, 64, 20);

        // Initially no sherds
        assert!(cache.get_decorated_pot_sherds(&pos).is_none());

        // Set sherds
        let sherds = vec![
            "minecraft:angler_pottery_sherd".to_string(),
            "minecraft:archer_pottery_sherd".to_string(),
            "minecraft:arms_up_pottery_sherd".to_string(),
            "minecraft:blade_pottery_sherd".to_string(),
        ];
        cache.set_decorated_pot_sherds(&pos, sherds.clone());

        // Get sherds
        let retrieved = cache.get_decorated_pot_sherds(&pos).unwrap();
        assert_eq!(retrieved.len(), 4);
        assert_eq!(retrieved[0], "minecraft:angler_pottery_sherd");

        // Remove sherds
        cache.remove_decorated_pot(&pos);
        assert!(cache.get_decorated_pot_sherds(&pos).is_none());
    }

    #[test]
    fn test_clear_chunk() {
        let mut cache = BlockEntityCache::new();

        // Add pots in chunk (0, 0) - coordinates 0-15
        cache.set_decorated_pot_sherds(&(5, 64, 10), vec!["test".to_string()]);
        cache.set_decorated_pot_sherds(&(8, 70, 12), vec!["test2".to_string()]);

        // Add pot in chunk (1, 0) - coordinates 16-31
        cache.set_decorated_pot_sherds(&(20, 64, 10), vec!["test3".to_string()]);

        // Clear chunk (0, 0)
        cache.clear_chunk(0, 0);

        // Pots in chunk (0, 0) should be gone
        assert!(cache.get_decorated_pot_sherds(&(5, 64, 10)).is_none());
        assert!(cache.get_decorated_pot_sherds(&(8, 70, 12)).is_none());

        // Pot in chunk (1, 0) should remain
        assert!(cache.get_decorated_pot_sherds(&(20, 64, 10)).is_some());
    }
}
