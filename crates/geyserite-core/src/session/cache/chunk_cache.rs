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
}

impl Default for ChunkCache {
    fn default() -> Self {
        Self::new()
    }
}
