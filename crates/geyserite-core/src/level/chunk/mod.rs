//! Chunk data structures for world storage
//!
//! Ported from: org/geysermc/geyser/level/chunk/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/chunk
//!
//! This module provides:
//! - Bit arrays for efficient block palette storage
//! - Block storage with automatic palette resizing
//! - Chunk sections (16x16x16 regions)

pub mod bitarray;
mod block_storage;
mod section;

pub use block_storage::{BlockStorage, SIZE as BLOCK_STORAGE_SIZE};
pub use section::{GeyserChunkSection, CHUNK_SECTION_VERSION};
