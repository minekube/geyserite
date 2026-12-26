//! Block storage with palette
//!
//! Ported from: org/geysermc/geyser/level/chunk/BlockStorage.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/BlockStorage.java
//!
//! Stores block data using a palette and bit array.
//! The bit array stores palette indices, and the palette maps indices to runtime IDs.

use bedrock_protocol_rs::types::VarIntWrite;
use bytes::BytesMut;

use super::bitarray::{BitArray, BitArrayVersion};

/// Block storage size (16x16x16)
pub const SIZE: usize = 4096;

/// Block storage with palette
#[derive(Clone)]
pub struct BlockStorage {
    /// Palette mapping index -> runtime ID
    palette: Vec<i32>,
    /// Bit array storing palette indices
    bit_array: BitArray,
}

impl BlockStorage {
    /// Create a new block storage filled with the given air block ID
    pub fn new(air_block_id: i32) -> Self {
        Self::with_version(air_block_id, BitArrayVersion::V2)
    }

    /// Create a new block storage with a specific bit array version
    pub fn with_version(air_block_id: i32, version: BitArrayVersion) -> Self {
        let mut palette = Vec::with_capacity(16);
        palette.push(air_block_id);

        Self {
            palette,
            bit_array: version.create_array(SIZE),
        }
    }

    /// Create from existing bit array and palette
    pub fn from_parts(bit_array: BitArray, palette: Vec<i32>) -> Self {
        Self { palette, bit_array }
    }

    /// The bits that an array ends up with whose palette starts with air and then grows to this size
    pub fn version_for(palette_size: usize) -> BitArrayVersion {
        let mut version = BitArrayVersion::V2;
        while palette_size - 1 > version.max_entry_value() as usize {
            match version.next() {
                Some(next) => version = next,
                None => break,
            }
        }
        version
    }

    /// Get the full block runtime ID at the given index
    pub fn get_full_block(&self, index: usize) -> i32 {
        let palette_index = self.bit_array.get(index) as usize;
        self.palette.get(palette_index).copied().unwrap_or(0)
    }

    /// Set the block at the given index to the given runtime ID
    pub fn set_full_block(&mut self, index: usize, runtime_id: i32) {
        let idx = self.id_for(runtime_id);
        self.bit_array.set(index, idx);
    }

    /// Get or create a palette index for the given runtime ID
    pub fn id_for(&mut self, runtime_id: i32) -> u32 {
        // Check if already in palette
        if let Some(index) = self.palette.iter().position(|&id| id == runtime_id) {
            return index as u32;
        }

        // Add to palette
        let index = self.palette.len();
        self.palette.push(runtime_id);

        // Check if we need to resize
        let version = self.bit_array.version();
        if index as u32 > version.max_entry_value() {
            if let Some(next_version) = version.next() {
                self.resize(next_version);
            }
        }

        index as u32
    }

    /// Resize the bit array to a larger version
    fn resize(&mut self, version: BitArrayVersion) {
        let mut new_bit_array = version.create_array(SIZE);
        for i in 0..SIZE {
            new_bit_array.set(i, self.bit_array.get(i));
        }
        self.bit_array = new_bit_array;
    }

    /// Write to network buffer
    pub fn write_to_network(&self, buffer: &mut BytesMut) {
        // Palette header: (version << 1) | runtime
        let header = (self.bit_array.version().id() << 1) | 1;
        buffer.extend_from_slice(&[header]);

        // Write words (little-endian)
        let words = self.bit_array.words();
        let start = buffer.len();
        buffer.resize(start + words.len() * 4, 0);
        for (bytes, word) in buffer[start..].as_chunks_mut::<4>().0.iter_mut().zip(words) {
            bytes.copy_from_slice(&word.to_le_bytes());
        }

        // Write palette size and entries
        self.bit_array.write_size_to_network(buffer, self.palette.len());
        for &id in &self.palette {
            buffer.write_var_int(id);
        }
    }

    /// Estimate the network size of this storage
    pub fn estimate_network_size(&self) -> usize {
        let mut size = 1; // Palette header
        size += self.bit_array.words().len() * 4;
        size += 3; // Palette size (assume max 3 bytes for VarInt)
        size += self.palette.len() * 3; // Palette entries (assume max 3 bytes each)
        size
    }

    /// Check if this storage is empty (all same block)
    pub fn is_empty(&self) -> bool {
        if self.palette.len() == 1 {
            return true;
        }
        // Check if all words are zero
        for &word in self.bit_array.words() {
            if word != 0 {
                return false;
            }
        }
        true
    }

    /// Get the palette
    pub fn palette(&self) -> &[i32] {
        &self.palette
    }

    /// Get the bit array
    pub fn bit_array(&self) -> &BitArray {
        &self.bit_array
    }

    /// Get mutable bit array
    pub fn bit_array_mut(&mut self) -> &mut BitArray {
        &mut self.bit_array
    }

    /// Copy this storage
    pub fn copy(&self) -> Self {
        Self {
            palette: self.palette.clone(),
            bit_array: self.bit_array.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_storage_basic() {
        let mut storage = BlockStorage::new(0); // Air = 0

        // All blocks start as air
        assert_eq!(storage.get_full_block(0), 0);

        // Set a block to stone (runtime ID 1)
        storage.set_full_block(0, 1);
        assert_eq!(storage.get_full_block(0), 1);

        // Set another block
        storage.set_full_block(100, 2);
        assert_eq!(storage.get_full_block(100), 2);
        assert_eq!(storage.get_full_block(0), 1); // First block unchanged
    }

    /// The client drops the connection if the palette is written with unsigned VarInts.
    #[test]
    fn test_palette_is_written_with_signed_var_ints() {
        let mut storage = BlockStorage::with_version(12530, BitArrayVersion::V1);
        storage.set_full_block(0, 65);

        let mut buffer = BytesMut::new();
        storage.write_to_network(&mut buffer);

        let words = 4096 / 32 * 4;
        assert_eq!(buffer[0], (1 << 1) | 1);
        assert_eq!(buffer[1..5], [1, 0, 0, 0]);
        // size 2, then 12530 and 65, all zigzag encoded
        assert_eq!(buffer[1 + words..], [4, 0xE4, 0xC3, 0x01, 0x82, 0x01]);
    }

    #[test]
    fn test_singleton_writes_no_palette_size() {
        let storage = BlockStorage::with_version(1, BitArrayVersion::V0);
        let mut buffer = BytesMut::new();
        storage.write_to_network(&mut buffer);
        assert_eq!(buffer[..], [1, 2]);
    }

    #[test]
    fn test_block_storage_palette_growth() {
        let mut storage = BlockStorage::new(0);

        // Add many different block types to force palette resize
        for i in 0..20 {
            storage.set_full_block(i, i as i32);
        }

        // Verify all blocks
        for i in 0..20 {
            assert_eq!(storage.get_full_block(i), i as i32);
        }
    }
}
