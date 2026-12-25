//! Chunk data structures for world storage
//!
//! Ported from: org/geysermc/geyser/level/chunk/GeyserChunk.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/chunk
//!
//! This module provides:
//! - Bit arrays for efficient block palette storage
//! - Block storage with automatic palette resizing
//! - Chunk sections (16x16x16 regions)

pub mod bitarray;
mod block_storage;
mod packed_chunk;
mod packed_section;
mod section;

pub use block_storage::{BlockStorage, SIZE as BLOCK_STORAGE_SIZE};
pub use packed_chunk::{index_in_chunk, PackedChunk, UnpackedSection};
pub use section::{GeyserChunkSection, CHUNK_SECTION_VERSION};

use geyserite_protocol_java::data::DataPalette;

/// A lightweight chunk that stores only block data sections
///
/// Unlike a full chunk, this doesn't store biomes, heightmaps, or block entities.
/// Used for efficient chunk data handling during translation.
///
/// Ported from: org/geysermc/geyser/level/chunk/GeyserChunk.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/chunk/GeyserChunk.java
#[derive(Debug, Clone)]
pub struct GeyserChunk {
    /// The chunk sections, indexed by Y coordinate
    sections: Vec<Option<DataPalette>>,
}

impl GeyserChunk {
    /// Create a new GeyserChunk from sections
    pub fn from(sections: Vec<Option<DataPalette>>) -> Self {
        Self { sections }
    }

    /// Get the sections
    pub fn sections(&self) -> &[Option<DataPalette>] {
        &self.sections
    }

    /// Get a mutable reference to sections
    pub fn sections_mut(&mut self) -> &mut Vec<Option<DataPalette>> {
        &mut self.sections
    }

    /// Get a specific section by index
    pub fn get_section(&self, index: usize) -> Option<&DataPalette> {
        self.sections.get(index).and_then(|s| s.as_ref())
    }

    /// Get the number of sections
    pub fn section_count(&self) -> usize {
        self.sections.len()
    }
}
