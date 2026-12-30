//! Chunk data structures for world storage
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
pub use packed_chunk::{index_in_chunk, PackedChunk, SectionBlocks, UnpackedSection};
pub use section::{GeyserChunkSection, CHUNK_SECTION_VERSION};
