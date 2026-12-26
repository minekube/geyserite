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
/// And how many there are, as small ones would make the search long
const MAXIMUM_CHUNKS: usize = 64;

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

impl TranslatedChunk {
    /// With the packed blocks, as they stay after the last player who has them
    fn size(&self) -> usize {
        self.data.len() + self.packed.size()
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
    #[cfg(test)]
    pub fn packed_with(&self, mappings: &Arc<BlockMappings>) -> Vec<PackedChunk> {
        let same = self.chunks.iter().filter(|(key, _)| Arc::ptr_eq(&key.mappings, mappings));
        same.map(|(_, chunk)| chunk.packed.clone()).collect()
    }

    pub fn get(&self, key: &ChunkKey) -> Option<TranslatedChunk> {
        // Players who are together ask for one of the last ones. If its blocks are lost, it has to be translated
        // again, because that stores them again for everybody.
        let (_, chunk) = self.chunks.iter().rev().find(|(known, _)| known.is(key))?;
        (!chunk.packed.is_lost()).then(|| chunk.clone())
    }

    pub fn add(&mut self, key: ChunkKey, chunk: TranslatedChunk) {
        // Two players can translate the same one at the same time
        let size = chunk.size();
        if size > MAXIMUM_BYTES || self.get(&key).is_some() {
            return;
        }
        self.bytes += size;
        self.chunks.push_back((key, chunk));
        while self.bytes > MAXIMUM_BYTES || self.chunks.len() > MAXIMUM_CHUNKS {
            let Some((_, oldest)) = self.chunks.pop_front() else { break };
            self.bytes -= oldest.size();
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
        let known = |chunks: &TranslatedChunks| (0..200).filter(|number| chunks.get(&key(*number)).is_some()).collect::<Vec<_>>();
        assert_eq!(known(&chunks), [6, 7, 8, 9]);

        (100..200).for_each(|number| chunks.add(key(number), chunk(10)));
        assert_eq!(known(&chunks), (136..200).collect::<Vec<_>>());
        assert_eq!(chunks.bytes, MAXIMUM_CHUNKS * 10);
    }

    #[test]
    fn the_packed_blocks_count_as_well() {
        use geyserite_protocol_java::data::chunk::DataPalette;
        use rand::rngs::StdRng;
        use rand::{Rng, SeedableRng};

        let mut random = StdRng::seed_from_u64(1);
        let mut sections = Vec::new();
        for _ in 0..24 {
            let mut section = DataPalette::create_for_block_state(0, 30_000);
            for index in 0..4096 {
                section.set(index & 0xF, index >> 8, index >> 4 & 0xF, random.gen_range(0..4000));
            }
            sections.push(section);
        }
        let packed = PackedChunk::new(&sections);
        assert!(packed.size() > 100_000, "noise can't be packed");
        let mut chunks = TranslatedChunks::default();
        let mappings: Arc<BlockMappings> = Arc::default();
        for number in 0..50 {
            let chunk = TranslatedChunk { packed: packed.clone(), section_count: 1, data: [0; 10].into() };
            chunks.add(ChunkKey::new(mappings.clone(), &[number], &[], &[]), chunk);
        }
        assert!(chunks.chunks.len() <= MAXIMUM_BYTES / packed.size() && chunks.chunks.len() > 1);
    }
}
