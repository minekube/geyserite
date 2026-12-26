//! Chunk section (16x16x16 block region)
//!
//! Ported from: org/geysermc/geyser/level/chunk/GeyserChunkSection.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/GeyserChunkSection.java
//!
//! A chunk section contains 16x16x16 blocks and is sent to Bedrock clients.
//! It uses palette-based storage for block data.

use bytes::BytesMut;

use super::block_storage::BlockStorage;

/// Current chunk section version (as of 1.19.80+)
pub const CHUNK_SECTION_VERSION: u8 = 9;

/// A 16x16x16 chunk section
pub struct GeyserChunkSection {
    /// Block storage layers (usually 2: main blocks + waterlogged state)
    storage: Vec<BlockStorage>,
    /// Sub-chunk index (y-level indicator)
    /// Counts up from 0x00 for y >= 0, down from 0xFF for y < 0
    sub_chunk_index: u8,
}

impl GeyserChunkSection {
    /// Create a new chunk section with air
    pub fn new(air_block_id: i32, sub_chunk_index: u8) -> Self {
        Self::with_storage(
            vec![
                BlockStorage::new(air_block_id),
                BlockStorage::new(air_block_id),
            ],
            sub_chunk_index,
        )
    }

    /// Create from existing storage
    pub fn with_storage(storage: Vec<BlockStorage>, sub_chunk_index: u8) -> Self {
        Self {
            storage,
            sub_chunk_index,
        }
    }

    /// Get the full block runtime ID at the given position and layer
    pub fn get_full_block(&self, x: usize, y: usize, z: usize, layer: usize) -> i32 {
        Self::check_bounds(x, y, z);
        assert!(layer < self.storage.len(), "Layer {layer} out of bounds");
        self.storage[layer].get_full_block(Self::block_position(x, y, z))
    }

    /// Set the block at the given position and layer
    pub fn set_full_block(&mut self, x: usize, y: usize, z: usize, layer: usize, runtime_id: i32) {
        Self::check_bounds(x, y, z);
        assert!(layer < self.storage.len(), "Layer {layer} out of bounds");
        self.storage[layer].set_full_block(Self::block_position(x, y, z), runtime_id);
    }

    /// Write this chunk section to a network buffer
    pub fn write_to_network(&self, buffer: &mut BytesMut) {
        buffer.extend_from_slice(&[CHUNK_SECTION_VERSION]);
        buffer.extend_from_slice(&[self.storage.len() as u8]);
        // Required for chunk version 9+
        buffer.extend_from_slice(&[self.sub_chunk_index]);

        for storage in &self.storage {
            storage.write_to_network(buffer);
        }
    }

    /// Estimate the network size of this section
    pub fn estimate_network_size(&self) -> usize {
        let mut size = 3; // Version + storage count + sub_chunk_index
        for storage in &self.storage {
            size += storage.estimate_network_size();
        }
        size
    }

    /// Get the block storage array
    pub fn storage(&self) -> &[BlockStorage] {
        &self.storage
    }

    /// Get mutable block storage array
    pub fn storage_mut(&mut self) -> &mut [BlockStorage] {
        &mut self.storage
    }

    /// Check if this section is empty (all air)
    pub fn is_empty(&self) -> bool {
        self.storage.iter().all(BlockStorage::is_empty)
    }

    /// Copy this section with a new sub-chunk index
    pub fn copy(&self, sub_chunk_index: u8) -> Self {
        Self {
            storage: self.storage.iter().map(BlockStorage::copy).collect(),
            sub_chunk_index,
        }
    }

    /// Get the sub-chunk index
    pub fn sub_chunk_index(&self) -> u8 {
        self.sub_chunk_index
    }

    /// Calculate block position index from x, y, z coordinates
    /// Layout: x << 8 | z << 4 | y (Bedrock format)
    #[inline]
    pub fn block_position(x: usize, y: usize, z: usize) -> usize {
        (x << 8) | (z << 4) | y
    }

    /// Check coordinate bounds
    fn check_bounds(x: usize, y: usize, z: usize) {
        assert!(x < 16, "x ({x}) out of bounds [0, 15]");
        assert!(y < 16, "y ({y}) out of bounds [0, 15]");
        assert!(z < 16, "z ({z}) out of bounds [0, 15]");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_section_basic() {
        let mut section = GeyserChunkSection::new(0, 0);

        // Set a block
        section.set_full_block(5, 5, 5, 0, 1);
        assert_eq!(section.get_full_block(5, 5, 5, 0), 1);
        assert_eq!(section.get_full_block(0, 0, 0, 0), 0); // Other blocks still air
    }

    #[test]
    fn test_block_position() {
        // Test a few positions
        assert_eq!(GeyserChunkSection::block_position(0, 0, 0), 0);
        assert_eq!(GeyserChunkSection::block_position(0, 1, 0), 1);
        assert_eq!(GeyserChunkSection::block_position(0, 0, 1), 16);
        assert_eq!(GeyserChunkSection::block_position(1, 0, 0), 256);
        assert_eq!(GeyserChunkSection::block_position(15, 15, 15), 4095);
    }

    #[test]
    fn test_chunk_section_write() {
        let section = GeyserChunkSection::new(0, 4);
        let mut buffer = BytesMut::new();
        section.write_to_network(&mut buffer);

        // Verify header
        assert_eq!(buffer[0], CHUNK_SECTION_VERSION);
        assert_eq!(buffer[1], 2); // 2 storage layers
        assert_eq!(buffer[2], 4); // Sub-chunk index
    }
}
