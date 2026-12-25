//! The blocks of the chunks that the server has sent
//!
//! Ported from: org/geysermc/geyser/session/cache/ChunkCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/ChunkCache.java
//! Ported from: org/geysermc/geyser/level/chunk/GeyserChunk.java
//!
//! Standalone has no world of its own, so `isCache()` is always true here.

use std::collections::HashMap;

use geyserite_protocol_java::data::chunk::DataPalette;

use super::shared_section::{self, SharedSection};
use crate::level::bedrock_dimension::BedrockDimension;

/// Java's AIR block state ID
pub const AIR_BLOCK_STATE: i32 = 0;

pub struct ChunkCache {
    /// The sections of the chunks from the lowest to the highest one
    chunks: HashMap<(i32, i32), Box<[SharedSection]>>,
    min_y: i32,
    height_y: i32,
}

impl Default for ChunkCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkCache {
    pub fn new() -> Self {
        let BedrockDimension { min_y, height, .. } = BedrockDimension::OVERWORLD;
        Self { chunks: HashMap::new(), min_y, height_y: height }
    }

    /// How many chunks are cached
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    pub fn min_y(&self) -> i32 {
        self.min_y
    }

    pub fn set_min_y(&mut self, min_y: i32) {
        self.min_y = min_y;
    }

    pub fn height_y(&self) -> i32 {
        self.height_y
    }

    pub fn set_height_y(&mut self, height_y: i32) {
        self.height_y = height_y;
    }

    /// The lowest section
    pub fn chunk_min_y(&self) -> i32 {
        self.min_y >> 4
    }

    /// How many sections a chunk has
    pub fn chunk_height_y(&self) -> usize {
        (self.height_y >> 4) as usize
    }

    pub fn add_to_cache(&mut self, x: i32, z: i32, sections: Vec<DataPalette>) {
        self.chunks.insert((x, z), sections.into_iter().map(SharedSection::new).collect());
        shared_section::clean_up();
    }

    /// Adds a chunk of air
    #[cfg(test)]
    pub(crate) fn add_empty_chunk(&mut self, x: i32, z: i32) {
        let air = DataPalette::create_for_block_state(
            AIR_BLOCK_STATE,
            crate::level::block::java_block::JavaBlock::total_states(),
        );
        self.add_to_cache(x, z, vec![air; self.chunk_height_y()]);
    }

    fn section_index(&self, section_y: i32) -> Option<usize> {
        usize::try_from(section_y - self.chunk_min_y()).ok()
    }

    /// The blocks of a section. All coordinates are the ones of the section, not of a block.
    pub fn chunk_section(&self, x: i32, y: i32, z: i32) -> Option<&SharedSection> {
        self.chunks.get(&(x, z))?.get(self.section_index(y)?)
    }

    pub fn chunk_section_mut(&mut self, x: i32, y: i32, z: i32) -> Option<&mut SharedSection> {
        let index = self.section_index(y)?;
        self.chunks.get_mut(&(x, z))?.get_mut(index)
    }

    pub fn update_block(&mut self, x: i32, y: i32, z: i32, block: i32) {
        if let Some(section) = self.chunk_section_mut(x >> 4, y >> 4, z >> 4) {
            section.set(local(x), local(y), local(z), block);
        }
    }

    /// The block at a position, or air if the chunk isn't loaded
    pub fn get_block_at(&self, x: i32, y: i32, z: i32) -> i32 {
        self.chunk_section(x >> 4, y >> 4, z >> 4)
            .map_or(AIR_BLOCK_STATE, |section| section.get(local(x), local(y), local(z)))
    }

    pub fn remove_chunk(&mut self, x: i32, z: i32) {
        self.chunks.remove(&(x, z));
    }

    /// Clears all entries in the chunk cache.
    /// The server is responsible for clearing chunk entries if out of render distance (for example)
    /// or switching dimensions, but it is the client that must clear sections in the event of proxy
    /// switches.
    pub fn clear(&mut self) {
        self.chunks.clear();
    }
}

/// The coordinate within a section
fn local(coordinate: i32) -> usize {
    (coordinate & 0xF) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_are_kept_until_the_chunk_is_removed() {
        let mut cache = ChunkCache::new();
        cache.add_empty_chunk(-1, 0);
        cache.update_block(-5, -64, 10, 42);
        cache.update_block(-5, 319, 10, 43);
        assert_eq!(cache.get_block_at(-5, -64, 10), 42);
        assert_eq!(cache.get_block_at(-5, 319, 10), 43);
        assert_eq!(cache.get_block_at(-6, -64, 10), AIR_BLOCK_STATE);

        cache.remove_chunk(-1, 0);
        assert_eq!(cache.get_block_at(-5, -64, 10), AIR_BLOCK_STATE);
    }

    #[test]
    fn blocks_outside_of_loaded_chunks_are_ignored() {
        let mut cache = ChunkCache::new();
        cache.add_empty_chunk(0, 0);
        for (x, y) in [(0, -65), (0, 320), (16, 64)] {
            cache.update_block(x, y, 0, 42);
            assert_eq!(cache.get_block_at(x, y, 0), AIR_BLOCK_STATE);
            assert!(cache.chunk_section(x >> 4, y >> 4, 0).is_none());
        }
    }

    #[test]
    fn the_sections_follow_the_height_of_the_dimension() {
        let mut cache = ChunkCache::new();
        cache.set_min_y(0);
        cache.set_height_y(256);
        cache.add_empty_chunk(0, 0);
        cache.update_block(0, 0, 0, 42);
        cache.update_block(0, 255, 0, 42);
        cache.update_block(0, -1, 0, 42);
        cache.update_block(0, 256, 0, 42);
        let blocks = [-1, 0, 255, 256].map(|y| cache.get_block_at(0, y, 0));
        assert_eq!(blocks, [0, 42, 42, 0]);
    }
}
