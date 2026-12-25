//! Chunk section data structure
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/chunk/ChunkSection.java
//! Link: https://github.com/GeyserMC/MCProtocolLib/blob/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/chunk/ChunkSection.java

use bytes::{Buf, Bytes};

use super::data_palette::DataPalette;
use super::palette::PaletteType;
use crate::error::{JavaProtocolError, Result};

/// Air block state ID
const AIR: i32 = 0;

/// A 16x16x16 chunk section
#[derive(Debug, Clone)]
pub struct ChunkSection {
    /// Non-air block count
    block_count: i16,
    fluid_count: i16,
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
            fluid_count: 0,
            block_data: DataPalette::create_for_block_state(initial_block_state, block_registry_size),
            biome_data: DataPalette::create_for_biome(initial_biome, biome_registry_size),
        }
    }

    /// Ported from: `MinecraftTypes.readChunkSection`
    pub fn read(
        buf: &mut Bytes,
        block_registry_size: usize,
        biome_registry_size: usize,
    ) -> Result<Self> {
        if buf.remaining() < 4 {
            return Err(JavaProtocolError::Decoding("Incomplete chunk section".to_string()));
        }
        Ok(Self {
            block_count: buf.get_i16(),
            fluid_count: buf.get_i16(),
            block_data: DataPalette::read(buf, PaletteType::BlockState, block_registry_size)?,
            biome_data: DataPalette::read(buf, PaletteType::Biome, biome_registry_size)?,
        })
    }

    /// The blocks and the biomes
    pub fn into_data(self) -> (DataPalette, DataPalette) {
        (self.block_data, self.biome_data)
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

    /// How many blocks are or contain a fluid
    pub fn fluid_count(&self) -> i16 {
        self.fluid_count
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_are_read_one_after_the_other() {
        let mut data = Vec::new();
        for (block, biome) in [(5, 2), (9, 3)] {
            data.extend(7i16.to_be_bytes());
            data.extend(1i16.to_be_bytes());
            data.extend([0, block, 0, biome]);
        }
        let mut buf = Bytes::from(data);
        for (block, biome) in [(5, 2), (9, 3)] {
            let section = ChunkSection::read(&mut buf, 30_000, 65).unwrap();
            assert_eq!((section.block_count(), section.fluid_count()), (7, 1));
            assert_eq!(section.block_data().get(15, 3, 1), block);
            assert_eq!(section.biome_data().get(3, 0, 1), biome);
        }
        assert!(!buf.has_remaining());
        assert!(ChunkSection::read(&mut buf, 30_000, 65).is_err());
    }
}
