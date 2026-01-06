//! Chunk cache - stores loaded chunks for translation
//!
//! Ported from: org/geysermc/geyser/session/cache/ChunkCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/ChunkCache.java

use std::collections::HashMap;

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
}

/// Cached chunk data
pub struct CachedChunk {
    pub position: ChunkPosition,
    // TODO: Add chunk data fields
    // sections: Vec<ChunkSection>,
    // biomes: Vec<i32>,
    // block_entities: Vec<BlockEntity>,
}

/// Cache of loaded chunks for a session
pub struct ChunkCache {
    chunks: HashMap<ChunkPosition, CachedChunk>,
}

impl ChunkCache {
    pub fn new() -> Self {
        Self {
            chunks: HashMap::new(),
        }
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

        // Get or log if chunk not loaded
        if let Some(_chunk) = self.chunks.get_mut(&position) {
            // TODO: Update the block in the chunk section
            // let section_index = (y >> 4) as usize;
            // let local_x = (x & 0xF) as usize;
            // let local_y = (y & 0xF) as usize;
            // let local_z = (z & 0xF) as usize;
            // chunk.set_block(section_index, local_x, local_y, local_z, block_state);
            tracing::trace!(
                "Set block at ({}, {}, {}) in chunk ({}, {}) to state {}",
                x, y, z, chunk_x, chunk_z, block_state
            );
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

        if let Some(_chunk) = self.chunks.get(&position) {
            // TODO: Get the block from the chunk section
            // let section_index = (y >> 4) as usize;
            // let local_x = (x & 0xF) as usize;
            // let local_y = (y & 0xF) as usize;
            // let local_z = (z & 0xF) as usize;
            // return chunk.get_block(section_index, local_x, local_y, local_z);
            0 // Placeholder
        } else {
            0 // Air for unloaded chunks
        }
    }
}

impl Default for ChunkCache {
    fn default() -> Self {
        Self::new()
    }
}
