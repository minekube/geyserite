//! Chunk section data structure
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/ChunkSection.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/ChunkSection.java

use super::data_palette::DataPalette;

/// Air block state ID
const AIR: i32 = 0;

/// A 16x16x16 chunk section
#[derive(Debug, Clone)]
pub struct ChunkSection {
    /// Non-air block count
    block_count: i16,
    /// Block state data
    block_data: DataPalette,
    /// Biome data
    biome_data: DataPalette,
}

impl ChunkSection {
    /// Create a new chunk section with initial states
    pub fn new(
        initial_block_state: i32,
        block_registry_size: usize,
        initial_biome: i32,
        biome_registry_size: usize,
    ) -> Self {
        Self {
            block_count: 0,
            block_data: DataPalette::create_for_block_state(initial_block_state, block_registry_size),
            biome_data: DataPalette::create_for_biome(initial_biome, biome_registry_size),
        }
    }

    /// Create from existing data (from network)
    pub fn from_data(block_count: i16, block_data: DataPalette, biome_data: DataPalette) -> Self {
        Self {
            block_count,
            block_data,
            biome_data,
        }
    }

    /// Copy constructor
    pub fn copy(&self) -> Self {
        Self {
            block_count: self.block_count,
            block_data: self.block_data.clone(),
            biome_data: self.biome_data.clone(),
        }
    }

    /// Get block at coordinates
    pub fn get_block(&self, x: usize, y: usize, z: usize) -> i32 {
        self.block_data.get(x, y, z)
    }

    /// Set block at coordinates
    pub fn set_block(&mut self, x: usize, y: usize, z: usize, state: i32) {
        let curr = self.block_data.set(x, y, z, state);
        if state != AIR && curr == AIR {
            self.block_count += 1;
        } else if state == AIR && curr != AIR {
            self.block_count -= 1;
        }
    }

    /// Check if the section has no non-air blocks
    pub fn is_block_count_empty(&self) -> bool {
        self.block_count == 0
    }

    /// Get non-air block count
    pub fn block_count(&self) -> i16 {
        self.block_count
    }

    /// Get block data palette
    pub fn block_data(&self) -> &DataPalette {
        &self.block_data
    }

    /// Get mutable block data palette
    pub fn block_data_mut(&mut self) -> &mut DataPalette {
        &mut self.block_data
    }

    /// Get biome data palette
    pub fn biome_data(&self) -> &DataPalette {
        &self.biome_data
    }

    /// Get mutable biome data palette
    pub fn biome_data_mut(&mut self) -> &mut DataPalette {
        &mut self.biome_data
    }
}
