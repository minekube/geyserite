//! Chunk cache - stores loaded chunks for translation
//!
//! Ported from: org/geysermc/geyser/session/cache/ChunkCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/ChunkCache.java

use std::collections::HashMap;

/// AIR block state ID (always 0 in Java Edition)
pub const AIR_BLOCK_STATE: i32 = 0;

/// Section size (16x16x16 blocks)
pub const SECTION_SIZE: usize = 16 * 16 * 16;

/// Position of a chunk
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkPosition {
    pub x: i32,
    pub z: i32,
}

impl ChunkPosition {
    pub fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    /// Convert to long key (same as Java's MathUtils.chunkPositionToLong)
    pub fn to_long(&self) -> i64 {
        ((self.x as i64) << 32) | ((self.z as i64) & 0xFFFFFFFF)
    }

    /// Create from long key
    pub fn from_long(key: i64) -> Self {
        Self {
            x: (key >> 32) as i32,
            z: key as i32,
        }
    }
}

/// A single chunk section (16x16x16 blocks)
///
/// Uses a simple array for block storage. Palette encoding like Java's
/// DataPalette could reduce memory usage, but the current approach is
/// sufficient for the session cache which only stores actively-used chunks.
#[derive(Clone)]
pub struct ChunkSection {
    /// Block states indexed by (y * 256 + z * 16 + x)
    blocks: Vec<i32>,
}

impl ChunkSection {
    /// Create a new empty section (all air)
    pub fn new() -> Self {
        Self {
            blocks: vec![AIR_BLOCK_STATE; SECTION_SIZE],
        }
    }

    /// Create a section filled with a block state
    pub fn filled(block_state: i32) -> Self {
        Self {
            blocks: vec![block_state; SECTION_SIZE],
        }
    }

    /// Get the block state at local coordinates
    #[inline]
    pub fn get(&self, x: usize, y: usize, z: usize) -> i32 {
        let index = (y << 8) | (z << 4) | x;
        self.blocks.get(index).copied().unwrap_or(AIR_BLOCK_STATE)
    }

    /// Set the block state at local coordinates
    #[inline]
    pub fn set(&mut self, x: usize, y: usize, z: usize, block_state: i32) {
        let index = (y << 8) | (z << 4) | x;
        if index < self.blocks.len() {
            self.blocks[index] = block_state;
        }
    }

    /// Check if all blocks are air
    pub fn is_empty(&self) -> bool {
        self.blocks.iter().all(|&b| b == AIR_BLOCK_STATE)
    }
}

impl Default for ChunkSection {
    fn default() -> Self {
        Self::new()
    }
}

/// Cached chunk data
///
/// Stores chunk sections for block state lookup.
/// Sections are lazily allocated - None means all air.
pub struct CachedChunk {
    pub position: ChunkPosition,
    /// Sections indexed by (y - min_y) >> 4
    /// None means all air in that section
    sections: Vec<Option<Box<ChunkSection>>>,
}

impl CachedChunk {
    /// Create a new chunk with the given number of sections
    pub fn new(position: ChunkPosition, section_count: usize) -> Self {
        Self {
            position,
            sections: vec![None; section_count],
        }
    }

    /// Create a chunk from section data
    pub fn from_sections(position: ChunkPosition, sections: Vec<Option<Box<ChunkSection>>>) -> Self {
        Self { position, sections }
    }

    /// Get the number of sections
    pub fn section_count(&self) -> usize {
        self.sections.len()
    }

    /// Get a section by index
    pub fn get_section(&self, index: usize) -> Option<&ChunkSection> {
        self.sections.get(index).and_then(|s| s.as_deref())
    }

    /// Get a mutable section by index, creating it if needed
    pub fn get_or_create_section(&mut self, index: usize) -> Option<&mut ChunkSection> {
        if index >= self.sections.len() {
            return None;
        }
        if self.sections[index].is_none() {
            self.sections[index] = Some(Box::new(ChunkSection::new()));
        }
        self.sections[index].as_deref_mut()
    }

    /// Set a section
    pub fn set_section(&mut self, index: usize, section: Option<Box<ChunkSection>>) {
        if index < self.sections.len() {
            self.sections[index] = section;
        }
    }

    /// Get block at local coordinates within this chunk
    pub fn get_block(&self, section_index: usize, x: usize, y: usize, z: usize) -> i32 {
        self.get_section(section_index)
            .map(|s| s.get(x, y, z))
            .unwrap_or(AIR_BLOCK_STATE)
    }

    /// Set block at local coordinates within this chunk
    pub fn set_block(&mut self, section_index: usize, x: usize, y: usize, z: usize, block_state: i32) {
        // Only create section if setting non-air block
        if block_state == AIR_BLOCK_STATE {
            if let Some(section) = self.sections.get_mut(section_index).and_then(|s| s.as_deref_mut()) {
                section.set(x, y, z, block_state);
            }
        } else if let Some(section) = self.get_or_create_section(section_index) {
            section.set(x, y, z, block_state);
        }
    }
}

/// Cache of loaded chunks for a session
pub struct ChunkCache {
    chunks: HashMap<ChunkPosition, CachedChunk>,
    /// Minimum Y coordinate (for section indexing)
    min_y: i32,
    /// Height in blocks
    height_y: i32,
}

impl ChunkCache {
    /// Default minimum Y (for standard worlds)
    pub const DEFAULT_MIN_Y: i32 = -64;
    /// Default height (for standard worlds)
    pub const DEFAULT_HEIGHT: i32 = 384;

    pub fn new() -> Self {
        Self {
            chunks: HashMap::new(),
            min_y: Self::DEFAULT_MIN_Y,
            height_y: Self::DEFAULT_HEIGHT,
        }
    }

    /// Get minimum Y
    pub fn min_y(&self) -> i32 {
        self.min_y
    }

    /// Set minimum Y
    pub fn set_min_y(&mut self, min_y: i32) {
        self.min_y = min_y;
    }

    /// Get height
    pub fn height_y(&self) -> i32 {
        self.height_y
    }

    /// Set height
    pub fn set_height_y(&mut self, height_y: i32) {
        self.height_y = height_y;
    }

    /// Get the number of sections based on height
    pub fn section_count(&self) -> usize {
        (self.height_y >> 4) as usize
    }

    /// Add or update a chunk
    pub fn add_chunk(&mut self, chunk: CachedChunk) {
        self.chunks.insert(chunk.position, chunk);
    }

    /// Remove a chunk
    pub fn remove_chunk(&mut self, position: ChunkPosition) -> Option<CachedChunk> {
        self.chunks.remove(&position)
    }

    /// Get a chunk
    pub fn get_chunk(&self, position: &ChunkPosition) -> Option<&CachedChunk> {
        self.chunks.get(position)
    }

    /// Get a mutable chunk
    pub fn get_chunk_mut(&mut self, position: &ChunkPosition) -> Option<&mut CachedChunk> {
        self.chunks.get_mut(position)
    }

    /// Clear all chunks
    pub fn clear(&mut self) {
        self.chunks.clear();
    }

    /// Get the number of cached chunks
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    /// Check if cache is empty
    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    /// Convert world Y to section index
    #[inline]
    fn y_to_section(&self, y: i32) -> Option<usize> {
        let shifted = y - self.min_y;
        if shifted < 0 || shifted >= self.height_y {
            return None;
        }
        Some((shifted >> 4) as usize)
    }

    /// Minimum section-level Y (i.e. `min_y >> 4`).
    ///
    /// Based on Java's `ChunkCache.getChunkMinY()`.
    #[inline]
    pub fn chunk_min_y(&self) -> i32 {
        self.min_y >> 4
    }

    /// Get (creating if absent) the block palette for the chunk section at
    /// the given *section-level* coordinates (i.e. `chunk_section_y` is
    /// `world_y >> 4`, not a block Y). Does not create the chunk column
    /// itself - only lazily-allocated sections within an already-loaded
    /// chunk column are created.
    ///
    /// Returns `None` if the chunk column isn't loaded, or the section index
    /// falls outside that chunk's section range.
    ///
    /// Based on Java's `ChunkCache.getChunkSection(chunkX, chunkY, chunkZ, true)`.
    pub fn get_or_create_chunk_section(
        &mut self,
        chunk_x: i32,
        chunk_section_y: i32,
        chunk_z: i32,
    ) -> Option<&mut ChunkSection> {
        let index = chunk_section_y - self.chunk_min_y();
        if index < 0 {
            return None;
        }

        let position = ChunkPosition::new(chunk_x, chunk_z);
        let chunk = self.chunks.get_mut(&position)?;
        chunk.get_or_create_section(index as usize)
    }

    /// Set a block at the given world coordinates
    ///
    /// This updates the cached block state. Used when receiving
    /// block update packets from the server.
    ///
    /// Based on Java's ChunkCache.updateBlock()
    pub fn set_block_at(&mut self, x: i32, y: i32, z: i32, block_state: i32) {
        let chunk_x = x >> 4;
        let chunk_z = z >> 4;
        let position = ChunkPosition::new(chunk_x, chunk_z);

        let section_index = match self.y_to_section(y) {
            Some(idx) => idx,
            None => {
                tracing::trace!(
                    "Block update at ({}, {}, {}) outside height range [{}, {})",
                    x, y, z, self.min_y, self.min_y + self.height_y
                );
                return;
            }
        };

        if let Some(chunk) = self.chunks.get_mut(&position) {
            let local_x = (x & 0xF) as usize;
            let local_y = (y & 0xF) as usize;
            let local_z = (z & 0xF) as usize;
            chunk.set_block(section_index, local_x, local_y, local_z, block_state);
        } else {
            // Block update for unloaded chunk - this is normal during rapid movement
            tracing::trace!(
                "Block update at ({}, {}, {}) for unloaded chunk ({}, {})",
                x, y, z, chunk_x, chunk_z
            );
        }
    }

    /// Get a block at the given world coordinates
    ///
    /// Returns the cached Java block state, or 0 (air) if the chunk is not loaded.
    pub fn get_block_at(&self, x: i32, y: i32, z: i32) -> i32 {
        let chunk_x = x >> 4;
        let chunk_z = z >> 4;
        let position = ChunkPosition::new(chunk_x, chunk_z);

        let section_index = match self.y_to_section(y) {
            Some(idx) => idx,
            None => return AIR_BLOCK_STATE,
        };

        if let Some(chunk) = self.chunks.get(&position) {
            let local_x = (x & 0xF) as usize;
            let local_y = (y & 0xF) as usize;
            let local_z = (z & 0xF) as usize;
            chunk.get_block(section_index, local_x, local_y, local_z)
        } else {
            AIR_BLOCK_STATE
        }
    }
}

impl Default for ChunkCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_section() {
        let mut section = ChunkSection::new();
        assert!(section.is_empty());

        section.set(0, 0, 0, 1);
        assert!(!section.is_empty());
        assert_eq!(section.get(0, 0, 0), 1);

        section.set(15, 15, 15, 42);
        assert_eq!(section.get(15, 15, 15), 42);
    }

    #[test]
    fn test_chunk_cache() {
        let mut cache = ChunkCache::new();
        cache.set_min_y(-64);
        cache.set_height_y(384);

        // Add a chunk
        let pos = ChunkPosition::new(0, 0);
        let chunk = CachedChunk::new(pos, cache.section_count());
        cache.add_chunk(chunk);

        // Set and get a block at world coordinates
        cache.set_block_at(5, 64, 10, 42);
        assert_eq!(cache.get_block_at(5, 64, 10), 42);

        // Unloaded chunk returns air
        assert_eq!(cache.get_block_at(100, 64, 100), AIR_BLOCK_STATE);
    }

    #[test]
    fn test_get_or_create_chunk_section() {
        let mut cache = ChunkCache::new();
        cache.set_min_y(-64);
        cache.set_height_y(384);
        assert_eq!(cache.chunk_min_y(), -4);

        // No chunk loaded yet - must not create one.
        assert!(cache.get_or_create_chunk_section(0, 4, 0).is_none());
        assert!(cache.is_empty());

        let pos = ChunkPosition::new(0, 0);
        let chunk = CachedChunk::new(pos, cache.section_count());
        cache.add_chunk(chunk);

        // Section 4 (world y 64..80) should be lazily created on first access.
        let section = cache
            .get_or_create_chunk_section(0, 4, 0)
            .expect("chunk column is loaded");
        assert!(section.is_empty());
        section.set(1, 0, 2, 55);
        assert_eq!(cache.get_chunk(&pos).unwrap().get_block(8, 1, 0, 2), 55);

        // Out of range section index (negative and above section_count) returns None.
        assert!(cache.get_or_create_chunk_section(0, -5, 0).is_none());
        assert!(cache.get_or_create_chunk_section(0, 1000, 0).is_none());
    }

    #[test]
    fn test_chunk_position_long() {
        let pos = ChunkPosition::new(100, -50);
        let key = pos.to_long();
        let recovered = ChunkPosition::from_long(key);
        assert_eq!(pos, recovered);
    }
}
