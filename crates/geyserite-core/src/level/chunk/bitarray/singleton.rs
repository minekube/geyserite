//! Singleton bit array implementation
//!
//! Ported from: org/geysermc/geyser/level/chunk/bitarray/SingletonBitArray.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/bitarray/SingletonBitArray.java
//!
//! This is a special case where all blocks in a section are the same (V0).
//! No storage is needed - just the palette entry.

use super::BitArrayVersion;

/// Singleton bit array for uniform sections (all same block)
#[derive(Debug, Clone, Copy)]
pub struct SingletonBitArray;

/// Empty word slice for singleton
const EMPTY_WORDS: &[u32] = &[];

impl SingletonBitArray {
    /// Set is a no-op for singleton arrays.
    ///
    /// Singleton arrays represent uniform sections where all blocks are the same
    /// (the first palette entry). The index and value parameters are intentionally
    /// unused as no actual storage exists.
    pub fn set(&mut self, _: usize, _: u32) {
        // No-op for singleton - all values are implicitly 0 (first palette entry)
    }

    /// Get always returns 0 (the first palette entry index).
    ///
    /// The index parameter is intentionally unused as singleton arrays have no
    /// actual storage - all positions implicitly map to palette entry 0.
    pub fn get(&self, _: usize) -> u32 {
        // Always returns 0 (first palette entry)
        0
    }

    pub fn size(&self) -> usize {
        // Standard chunk section size
        4096
    }

    pub fn words(&self) -> &[u32] {
        // No words needed
        EMPTY_WORDS
    }

    pub fn version(&self) -> BitArrayVersion {
        BitArrayVersion::V0
    }
}
