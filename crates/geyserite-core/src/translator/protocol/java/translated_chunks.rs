//! The chunks that were translated last, for the players who get the same ones a moment later
//!
//! No Java counterpart: Geyser translates a chunk for each player. Players who are together get the
//! same chunks at nearly the same time, so most of that work is done several times. A translated
//! chunk is large, so there is only room for a few, and nobody else holds them.

use std::collections::VecDeque;
use std::sync::Arc;

use parking_lot::Mutex;
use sha2::{Digest, Sha256};

use crate::level::chunk::PackedChunk;
use crate::registry::BlockMappings;

/// How many bytes the chunks have together at most
const MAXIMUM_BYTES: usize = 1024 * 1024;

/// Everything of a chunk that doesn't depend on the player
#[derive(Clone)]
pub struct TranslatedChunk {
    pub packed: PackedChunk,
    pub section_count: usize,
    /// The packet up to the block entities that the server has sent
    pub data: Arc<[u8]>,
}

/// All that a translated chunk depends on. The numbers that aren't a part of the hash are in it.
#[derive(Clone)]
pub struct ChunkKey {
    hash: [u8; 32],
    /// Each version of the client has its own blocks. Custom ones belong to it.
    mappings: Arc<BlockMappings>,
}

impl ChunkKey {
    pub fn new(mappings: Arc<BlockMappings>, numbers: &[i32], biomes: &[i32], chunk: &[u8]) -> Self {
        let mut hash = Sha256::new();
        // With the lengths, so that nothing can move from one part to the next
        for part in [numbers, biomes] {
            hash.update((part.len() as u64).to_le_bytes());
            part.iter().for_each(|number| hash.update(number.to_le_bytes()));
        }
        hash.update(chunk);
        Self { hash: hash.finalize().into(), mappings }
    }

    fn is(&self, other: &Self) -> bool {
        self.hash == other.hash && Arc::ptr_eq(&self.mappings, &other.mappings)
    }
}

#[derive(Default)]
pub struct TranslatedChunks {
    /// The oldest one is the first
    chunks: VecDeque<(ChunkKey, TranslatedChunk)>,
    bytes: usize,
}

pub static TRANSLATED: Mutex<TranslatedChunks> =
    Mutex::new(TranslatedChunks { chunks: VecDeque::new(), bytes: 0 });

impl TranslatedChunks {
    pub fn get(&self, key: &ChunkKey) -> Option<TranslatedChunk> {
        // Players who are together ask for one of the last ones
        self.chunks.iter().rev().find(|(known, _)| known.is(key)).map(|(_, chunk)| chunk.clone())
    }

    pub fn add(&mut self, key: ChunkKey, chunk: TranslatedChunk) {
        // Two players can translate the same one at the same time
        if chunk.data.len() > MAXIMUM_BYTES || self.get(&key).is_some() {
            return;
        }
        self.bytes += chunk.data.len();
        self.chunks.push_back((key, chunk));
        while self.bytes > MAXIMUM_BYTES {
            let Some((_, oldest)) = self.chunks.pop_front() else { break };
            self.bytes -= oldest.data.len();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(bytes: usize) -> TranslatedChunk {
        TranslatedChunk { packed: PackedChunk::new(&[]), section_count: 1, data: vec![0; bytes].into() }
    }

    #[test]
    fn everything_that_changes_the_packet_changes_the_key() {
        let mappings: Arc<BlockMappings> = Arc::default();
        let key = |numbers: &[i32], biomes: &[i32], chunk: &[u8]| ChunkKey::new(mappings.clone(), numbers, biomes, chunk);
        let one = key(&[1, 2], &[3], b"chunk");
        assert!(one.is(&key(&[1, 2], &[3], b"chunk")));
        for other in [
            key(&[1, 3], &[3], b"chunk"),
            key(&[1], &[2, 3], b"chunk"),
            key(&[1, 2], &[4], b"chunk"),
            key(&[1, 2], &[3], b"chunks"),
            ChunkKey::new(Arc::default(), &[1, 2], &[3], b"chunk"),
        ] {
            assert!(!one.is(&other));
        }
    }

    #[test]
    fn the_oldest_ones_make_room() {
        let mut chunks = TranslatedChunks::default();
        let mappings: Arc<BlockMappings> = Arc::default();
        let key = |number| ChunkKey::new(mappings.clone(), &[number], &[], &[]);
        for number in 0..10 {
            chunks.add(key(number), chunk(MAXIMUM_BYTES / 4));
            chunks.add(key(number), chunk(MAXIMUM_BYTES / 4));
        }
        chunks.add(key(10), chunk(MAXIMUM_BYTES + 1));
        assert_eq!(chunks.bytes, MAXIMUM_BYTES);
        let known: Vec<_> = (0..11).filter(|number| chunks.get(&key(*number)).is_some()).collect();
        assert_eq!(known, [6, 7, 8, 9]);
    }
}
