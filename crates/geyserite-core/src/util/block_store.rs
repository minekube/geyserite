//! Keeps the compressed chunks of a crowd in the byte store, so that everybody who joins there can get them
//!
//! One player gets about 7 MB of them, and in a lobby all get the same. In a small container they are in the file
//! most of the time.
//!
//! No Java counterpart: Java compresses each chunk for each player.

use std::sync::Arc;

use bedrock_protocol_rs::network::{keep_blocks_in, BlockStore, StoredBlocks};

use super::byte_store::{self, StoredBytes};

/// How many bytes there may be if they stay in memory. That is enough for one place.
const IN_MEMORY: usize = 8 * 1024 * 1024;
/// A container with less memory than this can only have them in a file
const SMALL_CONTAINER: u64 = 256 * 1024 * 1024;
/// How many there may be if they leave the memory
const IN_FILE: usize = 32 * 1024 * 1024;

pub fn start() {
    keep_blocks_in(Box::new(Blocks));
}

struct Blocks;

impl BlockStore for Blocks {
    fn store(&self, blocks: &[u8]) -> Arc<dyn StoredBlocks> {
        Arc::new(StoredBytes::new(blocks))
    }

    fn room(&self) -> usize {
        room(crate::memory::limit(), byte_store::frees_memory())
    }
}

impl StoredBlocks for StoredBytes {
    fn read(&self) -> Option<Arc<[u8]>> {
        StoredBytes::read(self)
    }
}

fn room(limit: Option<u64>, frees_memory: bool) -> usize {
    match limit {
        Some(_) if frees_memory => IN_FILE,
        Some(limit) if limit < SMALL_CONTAINER => 0,
        _ => IN_MEMORY,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_container_has_them_in_the_file_or_not_at_all() {
        const MIB: u64 = 1024 * 1024;
        assert_eq!(room(None, false), IN_MEMORY);
        assert_eq!(room(Some(64 * MIB), true), IN_FILE);
        assert_eq!(room(Some(64 * MIB), false), 0);
        assert_eq!(room(Some(256 * MIB), false), IN_MEMORY);
    }
}
