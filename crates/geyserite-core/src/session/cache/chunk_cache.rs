//! The blocks of the chunks that the server has sent
//!
//! Ported from: org/geysermc/geyser/session/cache/ChunkCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/ChunkCache.java
//! Ported from: org/geysermc/geyser/level/chunk/GeyserChunk.java
//!
//! Standalone has no world of its own, so `isCache()` is always true here.

use std::sync::Arc;

use hashbrown::HashMap;
use parking_lot::Mutex;
use rand::Rng;

use crate::level::bedrock_dimension::BedrockDimension;
use crate::level::chunk::{index_in_chunk, PackedChunk, UnpackedSection, BLOCK_STORAGE_SIZE};
use crate::origin::Shift;

/// Java's AIR block state ID
pub const AIR_BLOCK_STATE: i32 = 0;

/// More changes of a chunk than this are packed, at first
const MAXIMUM_CHANGES: usize = 32;
/// A whole section. More changes than this are always packed, or a server could fill the memory.
const MOST_CHANGES: usize = BLOCK_STORAGE_SIZE;

pub struct ChunkCache {
    /// In the order of their positions. A map would take twice the memory.
    chunks: Vec<CachedChunk>,
    /// Only for the few chunks that have some
    changes: HashMap<ChunkPosition, Changes>,
    recent: Mutex<RecentSections>,
    min_y: i32,
    height_y: i32,
}

type ChunkPosition = (i32, i32);

struct CachedChunk {
    position: ChunkPosition,
    packed: PackedChunk,
}

struct Changes {
    /// The blocks that are different by now, by [`index_in_chunk`] and in this order
    blocks: Vec<(u32, i32)>,
    /// With more than this the chunk is packed again. It doubles every time up to [`MOST_CHANGES`],
    /// or else a machine that switches more blocks than that would have its chunk packed with every
    /// packet.
    maximum: usize,
}

impl Default for Changes {
    fn default() -> Self {
        Self { blocks: Vec::new(), maximum: MAXIMUM_CHANGES }
    }
}

impl Changes {
    fn find(&self, index: u32) -> Result<usize, usize> {
        self.blocks.binary_search_by_key(&index, |(index, _)| *index)
    }
}

/// What was there before a block was replaced
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OldBlock {
    Known(i32),
    /// It would have to be read from the disk, which nobody should wait for. It can be the same as
    /// the new one.
    Unknown,
}

/// The sections that are read again and again: around the player, and where entities ask for blocks
#[derive(Default)]
struct RecentSections {
    sections: Vec<RecentSection>,
}

struct RecentSection {
    chunk: PackedChunk,
    index: usize,
    /// Or the block that the whole section consists of
    section: Result<Arc<UnpackedSection>, i32>,
    is_used: bool,
}

impl RecentSection {
    fn block(&self, index: usize) -> i32 {
        self.section.as_ref().map_or_else(|block| *block, |section| section.get(index))
    }
}

impl RecentSections {
    /// The player needs up to 8, and every item or projectile in the air one or two. A client that asks
    /// for blocks everywhere doesn't get more either.
    const MAXIMUM: usize = 64;

    /// The block at this index of the section, or the one that the whole section consists of. `None` if a
    /// broken disk has lost it, which isn't remembered.
    fn block(&mut self, chunk: &PackedChunk, section: usize, index: usize) -> Option<i32> {
        let is_it = |it: &&mut RecentSection| it.index == section && it.chunk == *chunk;
        if let Some(recent) = self.sections.iter_mut().find(is_it) {
            recent.is_used = true;
            return Some(recent.block(index));
        }
        let unpacked = chunk.section(section)?;
        if self.sections.len() == Self::MAXIMUM {
            // The oldest one that wasn't read lately, or one that is quickly read again. If all are
            // needed, not the oldest: every tick may read them in the same order, and then the next
            // one would always be the one that is gone.
            let unused = self.sections.iter().position(|it| !it.is_used);
            let one = unused.or_else(|| self.sections.iter().position(|it| it.section.is_err()));
            self.sections.remove(one.unwrap_or_else(|| rand::thread_rng().gen_range(0..Self::MAXIMUM)));
        }
        let section = RecentSection { chunk: chunk.clone(), index: section, section: unpacked, is_used: true };
        let block = section.block(index);
        self.sections.push(section);
        Some(block)
    }

    /// Whether a block of the section can be read without waiting for the disk
    fn can_read(&self, chunk: &PackedChunk, section: usize) -> bool {
        chunk.is_in_memory() || self.sections.iter().any(|it| it.index == section && it.chunk == *chunk)
    }

    /// Only keeps the sections that were read since the last call
    fn forget_unread(&mut self) {
        self.sections.retain_mut(|it| std::mem::take(&mut it.is_used));
        if self.sections.is_empty() {
            self.sections = Vec::new();
        }
    }

    fn forget(&mut self, chunk: &PackedChunk) {
        self.sections.retain(|it| it.chunk != *chunk);
    }
}

impl Default for ChunkCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ChunkCache {
    pub fn new() -> Self {
        let BedrockDimension { min_y, height, .. } = BedrockDimension::OVERWORLD;
        Self { chunks: Vec::new(), changes: HashMap::new(), recent: Mutex::default(), min_y, height_y: height }
    }

    /// How many chunks are cached
    pub fn len(&self) -> usize {
        self.chunks.len()
    }

    /// The number of the blocks of every chunk, see [`PackedChunk::number`]
    pub fn stored(&self) -> impl Iterator<Item = u32> + '_ {
        self.chunks.iter().map(|chunk| chunk.packed.number())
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

    /// The chunk has as many sections as fit into [`Self::chunk_height_y`]
    pub fn add_to_cache(&mut self, x: i32, z: i32, packed: PackedChunk) {
        self.changes.remove(&(x, z));
        match self.find((x, z)) {
            Ok(index) => {
                let old = std::mem::replace(&mut self.chunks[index].packed, packed);
                self.recent.get_mut().forget(&old);
            }
            Err(index) => {
                if self.chunks.len() == self.chunks.capacity() {
                    self.chunks.reserve_exact((self.chunks.len() / 8).max(16));
                }
                self.chunks.insert(index, CachedChunk { position: (x, z), packed });
            }
        }
    }

    /// Where the chunk is, or where it would have to be
    fn find(&self, position: ChunkPosition) -> Result<usize, usize> {
        self.chunks.binary_search_by_key(&position, |chunk| chunk.position)
    }

    /// Adds a chunk of air
    #[cfg(test)]
    pub(crate) fn add_empty_chunk(&mut self, x: i32, z: i32) {
        let air = geyserite_protocol_java::data::DataPalette::create_for_block_state(
            AIR_BLOCK_STATE,
            crate::level::block::java_block::JavaBlock::total_states(),
        );
        self.add_to_cache(x, z, PackedChunk::new(&vec![air; self.chunk_height_y()]));
    }

    /// Moves all chunks to the disk, as if nobody had read them for a while in a small container
    #[cfg(test)]
    pub(crate) fn move_to_file(&mut self) {
        self.recent.get_mut().sections.clear();
        self.chunks.iter().for_each(|chunk| chunk.packed.move_to_file());
    }

    #[cfg(test)]
    pub(crate) fn is_in_memory(&self, x: i32, z: i32) -> bool {
        self.chunks[self.find((x, z)).unwrap()].packed.is_in_memory()
    }

    /// The section from the lowest one of the chunk, if chunks have that many
    fn section_index(&self, y: i32) -> Option<usize> {
        let index = usize::try_from((y >> 4) - self.chunk_min_y()).ok()?;
        (index < self.chunk_height_y()).then_some(index)
    }

    /// Whether a section is loaded. All coordinates are the ones of the section, not of a block.
    pub fn has_section(&self, x: i32, y: i32, z: i32) -> bool {
        self.section_index(y << 4).is_some() && self.find((x, z)).is_ok()
    }

    pub fn update_block(&mut self, x: i32, y: i32, z: i32, block: i32) {
        self.replace_block(x, y, z, block);
        self.pack_changes(x >> 4, z >> 4);
    }

    /// Returns the block that was there before, or nothing and does nothing if the chunk isn't loaded.
    ///
    /// This never waits for the disk: a block of a chunk that isn't in memory only becomes a change of
    /// it, even if it is the same block. Whoever replaces blocks has to call [`Self::pack_changes`]
    /// after the last one.
    pub fn replace_block(&mut self, x: i32, y: i32, z: i32, block: i32) -> Option<OldBlock> {
        let section = self.section_index(y)?;
        let position = (x >> 4, z >> 4);
        let chunk = &self.chunks[self.find(position).ok()?];
        let index = index_in_chunk(section, local(x), local(y), local(z));
        let recent = self.recent.get_mut();
        let original = recent
            .can_read(&chunk.packed, section)
            .then(|| recent.block(&chunk.packed, section, index as usize % BLOCK_STORAGE_SIZE))
            .flatten();
        let is_original = original == Some(block);
        if is_original && !self.changes.contains_key(&position) {
            return Some(OldBlock::Known(block));
        }
        let changes = self.changes.entry(position).or_default();
        let place = changes.find(index);
        let blocks = &mut changes.blocks;
        let old = place.map_or(original, |place| Some(blocks[place].1));
        match place {
            Ok(place) if is_original => _ = blocks.remove(place),
            Ok(place) => blocks[place].1 = block,
            Err(_) if is_original => {}
            Err(place) => {
                if blocks.len() == blocks.capacity() {
                    blocks.reserve_exact((blocks.len() / 4).max(4));
                }
                blocks.insert(place, (index, block));
            }
        }
        if blocks.is_empty() && changes.maximum == MAXIMUM_CHANGES {
            self.forget_changes(position);
        }
        Some(old.map_or(OldBlock::Unknown, OldBlock::Known))
    }

    /// Makes the changes a part of the chunk if there are many of them
    pub fn pack_changes(&mut self, x: i32, z: i32) {
        let Ok(index) = self.find((x, z)) else { return };
        if let Some(changes) = self.changes.get_mut(&(x, z)).filter(|it| it.blocks.len() > it.maximum) {
            changes.maximum = (changes.maximum * 2).min(MOST_CHANGES);
            let packed = self.chunks[index].packed.with_changes(&std::mem::take(&mut changes.blocks));
            let old = std::mem::replace(&mut self.chunks[index].packed, packed);
            self.recent.get_mut().forget(&old);
        }
    }

    fn forget_changes(&mut self, position: ChunkPosition) {
        self.changes.remove(&position);
        if self.changes.is_empty() {
            self.changes.shrink_to_fit();
        }
    }

    /// The block at a position, or air if the chunk isn't loaded
    pub fn get_block_at(&self, x: i32, y: i32, z: i32) -> i32 {
        let position = (x >> 4, z >> 4);
        let (Some(section), Ok(chunk)) = (self.section_index(y), self.find(position)) else {
            return AIR_BLOCK_STATE;
        };
        let index = index_in_chunk(section, local(x), local(y), local(z));
        let change = self.changes.get(&position).and_then(|changes| Some(changes.blocks[changes.find(index).ok()?].1));
        change.unwrap_or_else(|| {
            let packed = &self.chunks[chunk].packed;
            let block = self.recent.lock().block(packed, section, index as usize % BLOCK_STORAGE_SIZE);
            block.unwrap_or(AIR_BLOCK_STATE)
        })
    }

    /// Gives the memory of the sections back that nobody has read since the last call
    pub fn forget_unread_sections(&self) {
        self.recent.lock().forget_unread();
    }

    pub fn remove_chunk(&mut self, x: i32, z: i32) {
        if let Ok(index) = self.find((x, z)) {
            let chunk = self.chunks.remove(index);
            self.forget_changes((x, z));
            self.recent.get_mut().forget(&chunk.packed);
        }
    }

    /// The positions of all chunks
    pub fn positions(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.chunks.iter().map(|chunk| chunk.position)
    }

    /// The chunk with all changes
    pub fn chunk(&self, position: (i32, i32)) -> Option<PackedChunk> {
        let packed = &self.chunks[self.find(position).ok()?].packed;
        Some(match self.changes.get(&position) {
            Some(changes) if !changes.blocks.is_empty() => packed.with_changes(&changes.blocks),
            _ => packed.clone(),
        })
    }

    pub(crate) fn shift(&mut self, by: Shift) {
        self.min_y = by.height(self.chunk_min_y()) << 4;
        self.chunks.iter_mut().for_each(|chunk| chunk.position = by.chunk(chunk.position));
        self.chunks.sort_unstable_by_key(|chunk| chunk.position);
        self.changes = std::mem::take(&mut self.changes).into_iter().map(|(at, it)| (by.chunk(at), it)).collect();
    }

    /// Clears all entries in the chunk cache.
    /// The server is responsible for clearing chunk entries if out of render distance (for example)
    /// or switching dimensions, but it is the client that must clear sections in the event of proxy
    /// switches.
    pub fn clear(&mut self) {
        self.chunks = Vec::new();
        self.changes = HashMap::new();
        self.recent.get_mut().sections.clear();
    }
}

/// The coordinate within a section
fn local(coordinate: i32) -> usize {
    (coordinate & 0xF) as usize
}

#[cfg(test)]
mod tests {
    use geyserite_protocol_java::data::DataPalette;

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
            assert_eq!(cache.replace_block(x, y, 0, 42), None);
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

    #[test]
    fn all_reads_give_the_same_as_without_packing() {
        use rand::rngs::StdRng;
        use rand::SeedableRng;

        const SECTIONS: i32 = 3;
        let mut random = StdRng::seed_from_u64(1);
        // Three players in the same world who get the same changes, except for the last one. The chunks
        // of the second one are sometimes in the file.
        let mut caches = [(); 3].map(|()| ChunkCache::new());
        for cache in &mut caches {
            cache.set_min_y(0);
            cache.set_height_y(SECTIONS * 16);
        }
        let mut world = std::collections::HashMap::<(i32, i32, i32), i32>::new();
        let mut last_world = world.clone();
        let (mut known, mut unknown) = (0, 0);
        for round in 0..60 {
            // Sometimes a chunk is sent again, or taken away
            let (chunk_x, chunk_z) = (random.gen_range(-1..2), random.gen_range(-1..2));
            let is_in = |(x, _, z): &(i32, i32, i32)| (x >> 4, z >> 4) == (chunk_x, chunk_z);
            world.retain(|position, _| !is_in(position));
            last_world.retain(|position, _| !is_in(position));
            if round % 10 == 9 {
                caches.iter_mut().for_each(|cache| cache.remove_chunk(chunk_x, chunk_z));
            } else {
                let sections: Vec<_> = (0..SECTIONS)
                    .map(|section| {
                        let first = random.gen_range(0..5);
                        let mut palette = DataPalette::create_for_block_state(first, 30_000);
                        let others = [0, 0, 100, 4000][random.gen_range(0..4)];
                        for _ in 0..others {
                            let [x, y, z] = [(); 3].map(|()| random.gen_range(0..16));
                            palette.set(x, y, z, random.gen_range(0..1 + others));
                        }
                        for (x, y, z) in (0..4096).map(|i| (i % 16, i / 256, i / 16 % 16)) {
                            let position = (chunk_x * 16 + x, section * 16 + y, chunk_z * 16 + z);
                            let block = palette.get(x as usize, y as usize, z as usize);
                            world.insert(position, block);
                            last_world.insert(position, block);
                        }
                        palette
                    })
                    .collect();
                let packed = PackedChunk::new(&sections);
                caches.iter_mut().for_each(|cache| cache.add_to_cache(chunk_x, chunk_z, packed.clone()));
            }
            for _ in 0..random.gen_range(0..200) {
                let position = (random.gen_range(-16..32), random.gen_range(-2..50), random.gen_range(-16..32));
                let (x, y, z) = position;
                let block = random.gen_range(0..40);
                let old = world.get(&position).copied();
                if random.gen_bool(0.02) {
                    caches[1].move_to_file();
                }
                world.entry(position).and_modify(|it| *it = block);
                caches[0].update_block(x, y, z, block);
                match caches[1].replace_block(x, y, z, block) {
                    Some(OldBlock::Unknown) => {
                        assert!(old.is_some());
                        unknown += 1;
                    }
                    replaced => {
                        assert_eq!(replaced, old.map(OldBlock::Known));
                        known += 1;
                    }
                }
                if random.gen_bool(0.5) {
                    last_world.entry(position).and_modify(|it| *it = block);
                    caches[2].update_block(x, y, z, block);
                }
            }
            for (x, z) in (-1..2).flat_map(|x| (-1..2).map(move |z| (x, z))) {
                caches[1].pack_changes(x, z);
            }
            for _ in 0..3000 {
                let position = (random.gen_range(-17..33), random.gen_range(-2..50), random.gen_range(-17..33));
                let (x, y, z) = position;
                let blocks = [0, 1, 2].map(|cache| caches[cache].get_block_at(x, y, z));
                let expected = world.get(&position).copied().unwrap_or(0);
                let last_expected = last_world.get(&position).copied().unwrap_or(0);
                assert_eq!(blocks, [expected, expected, last_expected], "{position:?}");
            }
            assert!(caches.iter().all(|cache| cache.recent.lock().sections.len() <= RecentSections::MAXIMUM));
        }
        assert!(known > 100 && unknown > 100, "{known} known, {unknown} unknown");
    }

    fn changes(cache: &ChunkCache) -> usize {
        cache.changes.get(&(0, 0)).map_or(0, |changes| changes.blocks.len())
    }

    #[test]
    fn many_changes_are_packed_and_shared() {
        let mut caches = [ChunkCache::new(), ChunkCache::new()];
        for cache in &mut caches {
            cache.add_empty_chunk(0, 0);
            for index in 0..=MAXIMUM_CHANGES as i32 {
                assert_eq!(changes(cache), index as usize);
                cache.update_block(index % 16, 64, index / 16, 5);
            }
            // What is undone isn't a change anymore
            cache.update_block(3, 64, 0, 6);
            assert_eq!(changes(cache), 1);
            cache.update_block(3, 64, 0, 5);
            assert_eq!(changes(cache), 0);
        }
        let [one, other] = caches.each_ref().map(|cache| &cache.chunks[0].packed);
        assert!(one == other);
    }

    #[test]
    fn a_large_machine_does_not_pack_its_chunk_all_the_time() {
        let mut cache = ChunkCache::new();
        cache.add_empty_chunk(0, 0);
        let mut packed = Vec::new();
        for round in 0..50 {
            for index in 0..100 {
                cache.replace_block(index % 16, 64, index / 16, 1 + round % 2);
            }
            cache.pack_changes(0, 0);
            packed.push(cache.chunks[0].packed.clone());
            assert!((0..100).all(|index| cache.get_block_at(index % 16, 64, index / 16) == 1 + round % 2));
        }
        packed.dedup();
        assert!(packed.len() <= 3, "{}", packed.len());
    }

    #[test]
    fn changes_do_not_wait_for_a_chunk_on_the_disk() {
        let mut cache = cache_with_mixed_sections(&[7]);
        cache.move_to_file();
        assert_eq!(cache.replace_block(0, 64, 0, 8), Some(OldBlock::Unknown));
        assert_eq!(cache.replace_block(0, 64, 0, 9), Some(OldBlock::Known(8)));
        // The same as before, but nobody can know that yet
        assert_eq!(cache.replace_block(1, 64, 0, 1), Some(OldBlock::Unknown));
        for x in 2..MAXIMUM_CHANGES as i32 {
            cache.update_block(x % 16, 64, x / 16, 1);
        }
        assert_eq!(cache.get_block_at(0, 64, 0), 9);
        assert!(!cache.is_in_memory(0, 0) && changes(&cache) == MAXIMUM_CHANGES);
        // One too many, now it is worth to read the chunk
        cache.update_block(0, 65, 0, 9);
        assert_eq!(changes(&cache), 0);
        assert_eq!([0, 1, 2].map(|x| cache.get_block_at(x, 64, 0)), [9, 1, 1]);
        assert_eq!([0, 16, 65].map(|y| cache.get_block_at(0, y, 0)), [7, 7, 9]);

        // Once the chunk is in memory again, what is the same isn't a change anymore
        let mut cache = cache_with_mixed_sections(&[7]);
        cache.move_to_file();
        cache.replace_block(1, 64, 0, 1);
        assert_eq!((cache.get_block_at(2, 64, 0), changes(&cache)), (1, 1));
        assert_eq!(cache.replace_block(1, 64, 0, 1), Some(OldBlock::Known(1)));
        assert_eq!(changes(&cache), 0);
    }

    #[test]
    fn a_server_can_not_make_the_changes_grow_forever() {
        let mut cache = ChunkCache::new();
        cache.add_empty_chunk(0, 0);
        for round in 1..=3 {
            for y in 0..128 {
                (0..256).for_each(|index| _ = cache.replace_block(index % 16, y, index / 16, round));
                cache.pack_changes(0, 0);
                assert!(changes(&cache) <= MOST_CHANGES);
            }
        }
        assert!((0..128).all(|y| cache.get_block_at(7, y, 9) == 3));
        assert!(cache.changes[&(0, 0)].blocks.capacity() <= MOST_CHANGES * 3 / 2);
    }

    /// Chunks in which no section consists of one block only. The lowest block of each is the given
    /// one, so that tests at the same time don't share them.
    fn cache_with_mixed_sections(blocks: &[i32]) -> ChunkCache {
        let mut cache = ChunkCache::new();
        for (x, block) in (0..).zip(blocks) {
            let mut section = DataPalette::create_for_block_state(1, 30_000);
            section.set(0, 0, 0, *block);
            cache.add_to_cache(x, 0, PackedChunk::new(&vec![section; 24]));
        }
        cache
    }

    #[test]
    fn many_sections_can_be_read_in_every_tick() {
        let cache = cache_with_mixed_sections(&[2]);
        let read = |cache: &ChunkCache| {
            (0..24).for_each(|section| assert_eq!(cache.get_block_at(0, section * 16 - 64, 0), 2));
            let recent = cache.recent.lock();
            recent.sections.iter().map(|it| Arc::as_ptr(it.section.as_ref().unwrap())).collect::<Vec<_>>()
        };
        let first = read(&cache);
        assert_eq!(first.len(), 24);
        for _ in 0..10 {
            cache.forget_unread_sections();
            assert_eq!(read(&cache), first, "a section was unpacked again");
        }
    }

    #[test]
    fn some_sections_too_many_do_not_unpack_all_of_them_in_every_tick() {
        const TICKS: usize = 50;
        let cache = cache_with_mixed_sections(&[4, 5, 6]);
        let mut unpacked = 0;
        for _ in 0..TICKS {
            for index in 0..RecentSections::MAXIMUM as i32 + 6 {
                let (x, y) = (index / 24, index % 24 * 16 - 64);
                let has = cache
                    .recent
                    .lock()
                    .sections
                    .iter()
                    .any(|it| (it.index as i32, &it.chunk) == (index % 24, &cache.chunks[x as usize].packed));
                unpacked += usize::from(!has);
                assert_eq!(cache.get_block_at(x * 16, y, 0), 4 + x);
            }
        }
        assert!(unpacked < TICKS * RecentSections::MAXIMUM / 2, "{unpacked} in {TICKS} ticks");
    }

    #[test]
    fn sections_that_nobody_reads_are_packed_again() {
        let cache = cache_with_mixed_sections(&[3]);
        assert_eq!([-64, 0].map(|y| cache.get_block_at(0, y, 0)), [3, 3]);
        let unpacked: Vec<_> =
            cache.recent.lock().sections.iter().map(|it| Arc::downgrade(it.section.as_ref().unwrap())).collect();
        cache.forget_unread_sections();
        assert_eq!(cache.get_block_at(0, 0, 0), 3);
        cache.forget_unread_sections();
        assert_eq!(unpacked.iter().map(std::sync::Weak::strong_count).collect::<Vec<_>>(), [0, 1]);
        cache.forget_unread_sections();
        assert_eq!(unpacked[1].strong_count(), 0);
        assert_eq!(cache.recent.lock().sections.capacity(), 0);
    }

    #[test]
    fn a_client_can_not_have_everything_unpacked() {
        let blocks: Vec<_> = (100..110).collect();
        let cache = cache_with_mixed_sections(&blocks);
        for (x, section) in (0..10).flat_map(|x| (0..24).map(move |section| (x, section))) {
            assert_eq!(cache.get_block_at(x * 16, section * 16 - 64, 0), 100 + x);
            assert!(cache.recent.lock().sections.len() <= RecentSections::MAXIMUM);
        }
    }

    #[test]
    fn a_player_only_has_a_number_for_each_chunk() {
        assert_eq!(size_of::<CachedChunk>(), 12);
        let mut cache = ChunkCache::new();
        let mut positions: Vec<_> = (-8..9).flat_map(|x| (-8..9).map(move |z| (x, z))).collect();
        positions.sort_by_key(|(x, z)| (x * 7 + z * 13) % 31);
        for (x, z) in &positions {
            cache.add_empty_chunk(*x, *z);
            cache.update_block(x * 16, 64, z * 16, 1 + x * 100 + z);
        }
        assert_eq!(cache.len(), 289);
        assert!(cache.chunks.capacity() < 340);
        for (x, z) in positions.iter().step_by(2) {
            cache.remove_chunk(*x, *z);
        }
        for (index, (x, z)) in positions.iter().enumerate() {
            let block = if index % 2 == 0 { AIR_BLOCK_STATE } else { 1 + x * 100 + z };
            assert_eq!(cache.get_block_at(x * 16, 64, z * 16), block);
            assert_eq!(cache.has_section(*x, 4, *z), index % 2 == 1);
        }
        assert!(!cache.has_section(positions[1].0, 20, positions[1].1));
    }

    #[test]
    fn a_new_chunk_does_not_have_the_changes_of_the_old_one() {
        let mut cache = ChunkCache::new();
        cache.add_empty_chunk(0, 0);
        cache.update_block(1, 64, 1, 5);
        cache.add_empty_chunk(0, 0);
        assert_eq!(cache.get_block_at(1, 64, 1), AIR_BLOCK_STATE);
        cache.update_block(1, 64, 1, 5);
        cache.remove_chunk(0, 0);
        cache.add_empty_chunk(0, 0);
        assert_eq!(cache.get_block_at(1, 64, 1), AIR_BLOCK_STATE);
        assert!(cache.changes.is_empty());
    }

    #[test]
    fn the_air_of_a_lost_chunk_is_not_taken_for_its_blocks() {
        let blocks = [400, 401];
        let packed = || {
            let mut section = DataPalette::create_for_block_state(blocks[0], 30_000);
            section.set(5, 5, 5, blocks[1]);
            PackedChunk::new(&vec![section; 24])
        };
        let mut cache = ChunkCache::new();
        cache.add_to_cache(0, 0, packed());
        cache.chunks[0].packed.lose();
        assert_eq!(cache.get_block_at(5, 5, 5), 0);
        // The client still has the block, so it has to hear that it is gone
        assert_eq!(cache.replace_block(5, 5, 5, 0), Some(OldBlock::Unknown));
        assert_eq!(cache.replace_block(5, 5, 5, 0), Some(OldBlock::Known(0)));

        // Somebody else gets the same chunk
        let _again = packed();
        assert_eq!([4, 5, 6].map(|x| cache.get_block_at(x, 5, 5)), [400, 0, 400]);
    }

    #[test]
    fn a_lost_chunk_takes_no_place_from_others() {
        // 24 sections each
        let mut cache = cache_with_mixed_sections(&[500, 501, 502, 503]);
        let places = |cache: &ChunkCache| {
            cache.recent.lock().sections.iter().map(|it| (it.chunk.clone(), it.index)).collect::<Vec<_>>()
        };
        for index in 0..RecentSections::MAXIMUM as i32 {
            cache.get_block_at(index / 24 * 16, index % 24 * 16 - 64, 0);
        }
        let before = places(&cache);
        assert_eq!(before.len(), RecentSections::MAXIMUM);
        let last = cache.find((3, 0)).unwrap();
        cache.chunks[last].packed.lose();
        (0..24).for_each(|section| assert_eq!(cache.get_block_at(48, section * 16 - 64, 0), 0));
        assert!(places(&cache) == before);
        assert_eq!(cache.replace_block(48, 0, 0, 0), Some(OldBlock::Unknown));
        assert!(places(&cache) == before);
    }
}
