//! The blocks of the chunks that the server has sent
//!
//! Ported from: org/geysermc/geyser/session/cache/ChunkCache.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/ChunkCache.java
//! Ported from: org/geysermc/geyser/level/chunk/GeyserChunk.java
//!
//! Standalone has no world of its own, so `isCache()` is always true here.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use hashbrown::HashMap;
use parking_lot::Mutex;

use crate::level::bedrock_dimension::BedrockDimension;
use crate::level::chunk::{index_in_chunk, PackedChunk, UnpackedSection, BLOCK_STORAGE_SIZE};

/// Java's AIR block state ID
pub const AIR_BLOCK_STATE: i32 = 0;

/// More changes of a chunk than this are packed, at first
const MAXIMUM_CHANGES: usize = 32;

/// Every chunk is packed after this many steps if it has changes, and not all of them at once
const PACKING_STEPS: u64 = 48;
const PACKING_STEP: Duration = Duration::from_secs(5);

pub struct ChunkCache {
    chunks: HashMap<(i32, i32), CachedChunk>,
    recent: Mutex<RecentSections>,
    /// The step until which the chunks with changes were packed
    packed_until: u64,
    min_y: i32,
    height_y: i32,
}

struct CachedChunk {
    packed: Arc<PackedChunk>,
    /// Most chunks have none
    changes: Option<Box<Changes>>,
}

struct Changes {
    /// The blocks that are different by now, by [`index_in_chunk`]
    blocks: BTreeMap<u32, i32>,
    /// With more than this the chunk is packed again. It doubles every time, or else a machine that
    /// switches more blocks than that would have its chunk packed with every packet.
    maximum: usize,
}

impl Default for Changes {
    fn default() -> Self {
        Self { blocks: BTreeMap::new(), maximum: MAXIMUM_CHANGES }
    }
}

impl CachedChunk {
    fn change(&self, index: u32) -> Option<i32> {
        self.changes.as_ref()?.blocks.get(&index).copied()
    }

    fn pack_changes(&mut self, recent: &mut RecentSections) {
        let Some(changes) = self.changes.as_mut().filter(|changes| !changes.blocks.is_empty()) else { return };
        let packed = self.packed.with_changes(&std::mem::take(&mut changes.blocks));
        if changes.maximum == MAXIMUM_CHANGES {
            self.changes = None;
        }
        recent.forget(&std::mem::replace(&mut self.packed, packed));
    }
}

/// The sections that are read again and again: around the player, and where entities ask for blocks
#[derive(Default)]
struct RecentSections {
    sections: Vec<RecentSection>,
}

struct RecentSection {
    chunk: Arc<PackedChunk>,
    index: usize,
    section: Arc<UnpackedSection>,
    is_used: bool,
}

impl RecentSections {
    /// The player needs up to 8, and every item or projectile in the air one or two. A client that asks
    /// for blocks everywhere doesn't get more either.
    const MAXIMUM: usize = 64;

    /// The block at this index of the section, or the one that the whole section consists of
    fn block(&mut self, chunk: &Arc<PackedChunk>, section: usize, index: usize) -> i32 {
        let is_it = |it: &&mut RecentSection| it.index == section && Arc::ptr_eq(&it.chunk, chunk);
        if let Some(recent) = self.sections.iter_mut().find(is_it) {
            recent.is_used = true;
            return recent.section.get(index);
        }
        let unpacked = match chunk.section(section) {
            Ok(section) => section,
            Err(state) => return state,
        };
        let block = unpacked.get(index);
        if self.sections.len() == Self::MAXIMUM {
            // The oldest one that wasn't read lately
            let unused = self.sections.iter().position(|it| !it.is_used);
            self.sections.remove(unused.unwrap_or(0));
        }
        self.sections.push(RecentSection { chunk: chunk.clone(), index: section, section: unpacked, is_used: true });
        block
    }

    /// Only keeps the sections that were read since the last call
    fn forget_unread(&mut self) {
        self.sections.retain_mut(|it| std::mem::take(&mut it.is_used));
        if self.sections.is_empty() {
            self.sections = Vec::new();
        }
    }

    fn forget(&mut self, chunk: &Arc<PackedChunk>) {
        self.sections.retain(|it| !Arc::ptr_eq(&it.chunk, chunk));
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
        Self { chunks: HashMap::new(), recent: Mutex::default(), packed_until: 0, min_y, height_y: height }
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

    pub fn add_to_cache(&mut self, x: i32, z: i32, packed: Arc<PackedChunk>) {
        if let Some(old) = self.chunks.insert((x, z), CachedChunk { packed, changes: None }) {
            self.recent.get_mut().forget(&old.packed);
        }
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

    /// The section from the lowest one of the chunk
    fn section_index(&self, y: i32) -> Option<usize> {
        usize::try_from((y >> 4) - self.chunk_min_y()).ok()
    }

    /// Whether a section is loaded. All coordinates are the ones of the section, not of a block.
    pub fn has_section(&self, x: i32, y: i32, z: i32) -> bool {
        let index = self.section_index(y << 4);
        self.chunks.get(&(x, z)).zip(index).is_some_and(|(chunk, index)| chunk.packed.has_section(index))
    }

    pub fn update_block(&mut self, x: i32, y: i32, z: i32, block: i32) {
        self.replace_block(x, y, z, block);
        self.pack_changes(x >> 4, z >> 4);
    }

    /// Returns the block that was there before, or nothing and does nothing if the chunk isn't loaded.
    ///
    /// Whoever replaces blocks has to call [`Self::pack_changes`] after the last one.
    pub fn replace_block(&mut self, x: i32, y: i32, z: i32, block: i32) -> Option<i32> {
        let section = self.section_index(y)?;
        let chunk = self.chunks.get_mut(&(x >> 4, z >> 4))?;
        if !chunk.packed.has_section(section) {
            return None;
        }
        let index = index_in_chunk(section, local(x), local(y), local(z));
        let original = self.recent.get_mut().block(&chunk.packed, section, index as usize % BLOCK_STORAGE_SIZE);
        let changes = chunk.changes.get_or_insert_default();
        let blocks = &mut changes.blocks;
        let old = if block == original { blocks.remove(&index) } else { blocks.insert(index, block) };
        if blocks.is_empty() && changes.maximum == MAXIMUM_CHANGES {
            chunk.changes = None;
        }
        Some(old.unwrap_or(original))
    }

    /// Makes the changes a part of the chunk if there are many of them
    pub fn pack_changes(&mut self, x: i32, z: i32) {
        let Some(chunk) = self.chunks.get_mut(&(x, z)) else { return };
        if let Some(changes) = chunk.changes.as_mut().filter(|it| it.blocks.len() > it.maximum) {
            changes.maximum *= 2;
            chunk.pack_changes(self.recent.get_mut());
        }
    }

    /// The block at a position, or air if the chunk isn't loaded
    pub fn get_block_at(&self, x: i32, y: i32, z: i32) -> i32 {
        let (Some(section), Some(chunk)) = (self.section_index(y), self.chunks.get(&(x >> 4, z >> 4))) else {
            return AIR_BLOCK_STATE;
        };
        let index = index_in_chunk(section, local(x), local(y), local(z));
        chunk.change(index).unwrap_or_else(|| {
            self.recent.lock().block(&chunk.packed, section, index as usize % BLOCK_STORAGE_SIZE)
        })
    }

    /// Gives the memory back that nobody needs anymore, to be called every few seconds. The time has to
    /// be the same one for all players.
    pub fn clean_up(&mut self, time: Duration) {
        self.recent.get_mut().forget_unread();

        // Players who came at different times have got different blocks and different changes. All of
        // them pack a chunk at the same time, so that it is the same one again afterwards.
        let step = time.as_secs() / PACKING_STEP.as_secs();
        let last_step = std::mem::replace(&mut self.packed_until, step);
        let is_due = |(x, z): (i32, i32)| {
            let first = (x.wrapping_mul(7) ^ z.wrapping_mul(13)).rem_euclid(PACKING_STEPS as i32) as u64;
            (last_step.max(step.saturating_sub(PACKING_STEPS))..step).any(|it| it % PACKING_STEPS == first)
        };
        for (position, chunk) in &mut self.chunks {
            if chunk.changes.is_some() && is_due(*position) {
                chunk.pack_changes(self.recent.get_mut());
            }
        }
    }

    pub fn remove_chunk(&mut self, x: i32, z: i32) {
        if let Some(chunk) = self.chunks.remove(&(x, z)) {
            self.recent.get_mut().forget(&chunk.packed);
        }
    }

    /// Clears all entries in the chunk cache.
    /// The server is responsible for clearing chunk entries if out of render distance (for example)
    /// or switching dimensions, but it is the client that must clear sections in the event of proxy
    /// switches.
    pub fn clear(&mut self) {
        self.chunks.clear();
        self.recent.get_mut().sections.clear();
        PackedChunk::forget_unused();
    }
}

impl Drop for ChunkCache {
    fn drop(&mut self) {
        self.clear();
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
        use rand::{Rng, SeedableRng};

        const SECTIONS: i32 = 3;
        let mut random = StdRng::seed_from_u64(1);
        // Three players in the same world who get the same changes, except for the last one
        let mut caches = [(); 3].map(|()| ChunkCache::new());
        for cache in &mut caches {
            cache.set_min_y(0);
            cache.set_height_y(SECTIONS * 16);
        }
        let mut world = std::collections::HashMap::<(i32, i32, i32), i32>::new();
        let mut last_world = world.clone();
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
                            palette.set(x, y, z, random.gen_range(0..1 + others as i32));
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
                world.entry(position).and_modify(|it| *it = block);
                caches[0].update_block(x, y, z, block);
                assert_eq!(caches[1].replace_block(x, y, z, block), old);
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
    }

    fn changes(cache: &ChunkCache) -> usize {
        cache.chunks[&(0, 0)].changes.as_ref().map_or(0, |changes| changes.blocks.len())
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
        let [one, other] = caches.each_ref().map(|cache| &cache.chunks[&(0, 0)].packed);
        assert!(Arc::ptr_eq(one, other));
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
            packed.push(cache.chunks[&(0, 0)].packed.clone());
            assert!((0..100).all(|index| cache.get_block_at(index % 16, 64, index / 16) == 1 + round % 2));
        }
        packed.dedup_by(|one, other| Arc::ptr_eq(one, other));
        assert!(packed.len() <= 3, "{}", packed.len());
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
        let mut cache = cache_with_mixed_sections(&[2]);
        let read = |cache: &ChunkCache| {
            (0..24).for_each(|section| assert_eq!(cache.get_block_at(0, section * 16 - 64, 0), 2));
            let recent = cache.recent.lock();
            recent.sections.iter().map(|it| Arc::as_ptr(&it.section)).collect::<Vec<_>>()
        };
        let first = read(&cache);
        assert_eq!(first.len(), 24);
        for _ in 0..10 {
            cache.clean_up(Duration::ZERO);
            assert_eq!(read(&cache), first, "a section was unpacked again");
        }
    }

    #[test]
    fn sections_that_nobody_reads_are_packed_again() {
        let mut cache = cache_with_mixed_sections(&[3]);
        assert_eq!([-64, 0].map(|y| cache.get_block_at(0, y, 0)), [3, 3]);
        let unpacked: Vec<_> = cache.recent.lock().sections.iter().map(|it| Arc::downgrade(&it.section)).collect();
        cache.clean_up(Duration::ZERO);
        assert_eq!(cache.get_block_at(0, 0, 0), 3);
        cache.clean_up(Duration::ZERO);
        assert_eq!(unpacked.iter().map(|it| it.strong_count()).collect::<Vec<_>>(), [0, 1]);
        cache.clean_up(Duration::ZERO);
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
    fn players_who_came_at_different_times_share_their_chunks_again() {
        let mut world = DataPalette::create_for_block_state(1, 30_000);
        world.set(0, 0, 0, 200);
        let mut caches = Vec::new();
        for (time, x) in (0..5).zip(1..) {
            // Everybody gets the world as it is then, and all the changes after that
            let mut cache = ChunkCache::new();
            cache.set_min_y(0);
            cache.set_height_y(16);
            cache.clean_up(Duration::from_secs(time));
            cache.add_to_cache(0, 0, PackedChunk::new(std::slice::from_ref(&world)));
            caches.push(cache);
            world.set(x as usize, 0, 0, 7);
            caches.iter_mut().for_each(|cache| cache.update_block(x, 0, 0, 7));
        }
        let different = |caches: &[ChunkCache]| {
            let mut chunks: Vec<_> = caches.iter().map(|cache| Arc::as_ptr(&cache.chunks[&(0, 0)].packed)).collect();
            chunks.sort();
            chunks.dedup();
            chunks.len()
        };
        assert_eq!(different(&caches), 5);
        // Not all of them are called at the same moment
        for (cache, late) in caches.iter_mut().zip(0..) {
            cache.clean_up(Duration::from_secs(late) + PACKING_STEP * PACKING_STEPS as u32);
        }
        assert_eq!(different(&caches), 1);
        for (cache, x) in caches.iter().flat_map(|cache| (0..7).map(move |x| (cache, x))) {
            assert_eq!(cache.get_block_at(x, 0, 0), world.get(x as usize, 0, 0));
        }
    }
}
