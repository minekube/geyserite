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
    /// Empty in Java too: there is only one block, the first of the palette
    pub fn set(&mut self, _: usize, _: u32) {}

    /// Always the first of the palette, as in Java
    pub fn get(&self, _: usize) -> u32 {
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
