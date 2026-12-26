//! The blocks of the chunks that players see, which are nearly all of what they need memory for
//!
//! Java keeps every chunk as the server has sent it, once for each player. But blocks are only read
//! one by one and nearly always in the same few sections, so here they are packed. Whoever gets the
//! same chunk shares it, and a section is only unpacked while somebody reads it.

use std::collections::BTreeMap;
use std::hash::BuildHasher;
use std::sync::{Arc, LazyLock, Weak};

use geyserite_protocol_java::data::chunk::{BitStorage, DataPalette, Palette};
use hashbrown::hash_map::Entry;
use hashbrown::{DefaultHashBuilder, HashMap};
use parking_lot::Mutex;
use sha2::{Digest, Sha256};

use super::packed_section::{pack, unpack};
use super::BLOCK_STORAGE_SIZE;

/// What isn't in the palette
const AIR: i32 = 0;

/// The sections of a chunk, which never change
#[derive(Debug)]
pub struct PackedChunk {
    /// The sections one after the other. Each of them starts with the number of its bytes after
    /// that, or 0 if it consists of one block only, whose state follows. Otherwise the number of
    /// different blocks follows, their states and what [`pack`] made of the blocks. All numbers are
    /// of variable length.
    ///
    /// The same blocks always are the same bytes, no matter how the server has sent them.
    data: Box<[u8]>,
    /// The sections that somebody reads right now
    unpacked: Mutex<Vec<(u8, Weak<UnpackedSection>)>>,
}

/// The place of a block in a chunk: its section, and then as in Java
pub fn index_in_chunk(section: usize, x: usize, y: usize, z: usize) -> u32 {
    (section << 12 | y << 8 | z << 4 | x) as u32
}

impl PackedChunk {
    pub fn new(sections: &[DataPalette]) -> Arc<Self> {
        let mut data = Vec::new();
        for section in sections {
            write_section(&mut data, section);
        }
        KNOWN.lock().share(data)
    }

    /// The same for sections that were read from these bytes. Often another player got them before.
    pub fn from_network(bytes: &[u8], sections: &[DataPalette]) -> Arc<Self> {
        let digest: [u8; 32] = Sha256::new().chain_update([sections.len() as u8]).chain_update(bytes).finalize().into();
        let key = u128::from_le_bytes(digest[..16].try_into().expect("a digest is longer"));
        if let Some(chunk) = KNOWN.lock().by_source.get(&key).and_then(Weak::upgrade) {
            return chunk;
        }
        let chunk = Self::new(sections);
        KNOWN.lock().by_source.insert(key, Arc::downgrade(&chunk));
        chunk
    }

    /// The same chunk with other blocks at some places, see [`index_in_chunk`]
    pub fn with_changes(&self, changes: &BTreeMap<u32, i32>) -> Arc<Self> {
        let mut data = Vec::with_capacity(self.data.len());
        for (index, section) in self.sections().enumerate() {
            let first = index_in_chunk(index, 0, 0, 0);
            let mut changes = changes.range(first..first + BLOCK_STORAGE_SIZE as u32).peekable();
            if changes.peek().is_none() {
                section.copy_to(&mut data);
                continue;
            }
            let mut states = section.states();
            for (index, state) in changes {
                states[(index - first) as usize] = *state;
            }
            write_states(&mut data, &states);
        }
        KNOWN.lock().share(data)
    }

    /// For when somebody has left a world
    pub fn forget_unused() {
        KNOWN.lock().forget_unused();
    }

    pub fn has_section(&self, index: usize) -> bool {
        self.sections().nth(index).is_some()
    }

    /// The section, if it doesn't consist of one block only
    pub fn section(&self, index: usize) -> Result<Arc<UnpackedSection>, i32> {
        let section = match self.sections().nth(index) {
            None => return Err(AIR),
            Some(Section::Uniform(state)) => return Err(state),
            Some(Section::Mixed(section)) => section,
        };
        let mut unpacked = self.unpacked.lock();
        let known = unpacked.iter().find(|(known, _)| usize::from(*known) == index);
        if let Some(section) = known.and_then(|(_, section)| section.upgrade()) {
            return Ok(section);
        }
        unpacked.retain(|(_, section)| section.strong_count() > 0);
        let section = Arc::new(UnpackedSection::new(section));
        unpacked.push((index as u8, Arc::downgrade(&section)));
        Ok(section)
    }

    fn sections(&self) -> impl Iterator<Item = Section<'_>> {
        let mut rest = &*self.data;
        std::iter::from_fn(move || {
            if rest.is_empty() {
                return None;
            }
            let length = read_number(&mut rest) as usize;
            if length == 0 {
                return Some(Section::Uniform(read_number(&mut rest) as i32));
            }
            let (section, others) = rest.split_at(length);
            rest = others;
            Some(Section::Mixed(section))
        })
    }
}

enum Section<'a> {
    Uniform(i32),
    Mixed(&'a [u8]),
}

impl Section<'_> {
    fn copy_to(&self, data: &mut Vec<u8>) {
        match self {
            Self::Uniform(state) => write_uniform(data, *state),
            Self::Mixed(section) => {
                write_number(data, section.len() as u32);
                data.extend_from_slice(section);
            }
        }
    }

    fn states(&self) -> [i32; BLOCK_STORAGE_SIZE] {
        match self {
            Self::Uniform(state) => [*state; BLOCK_STORAGE_SIZE],
            Self::Mixed(section) => {
                let (palette, ids) = read_mixed(section);
                ids.map(|id| palette[usize::from(id)])
            }
        }
    }
}

/// A section that is fast to read
#[derive(Debug)]
pub struct UnpackedSection {
    /// The memory of the section itself stays as long as somebody remembers that it was there
    palette: Box<[i32]>,
    ids: BitStorage,
}

impl UnpackedSection {
    fn new(section: &[u8]) -> Self {
        let (palette, ids) = read_mixed(section);
        let bits = usize::BITS - (palette.len() - 1).leading_zeros();
        Self { ids: BitStorage::from_values(bits as u8, &ids), palette }
    }

    /// The block at this index in Java's order
    pub fn get(&self, index: usize) -> i32 {
        self.palette[self.ids.get(index) as usize]
    }
}

fn read_mixed(mut section: &[u8]) -> (Box<[i32]>, [u16; BLOCK_STORAGE_SIZE]) {
    let count = read_number(&mut section) as usize;
    let palette = (0..count).map(|_| read_number(&mut section) as i32).collect();
    (palette, unpack(section, count))
}

fn write_uniform(data: &mut Vec<u8>, state: i32) {
    write_number(data, 0);
    write_number(data, state as u32);
}

fn write_section(data: &mut Vec<u8>, section: &DataPalette) {
    let Some(storage) = section.storage() else {
        return write_uniform(data, section.palette().id_to_state(0));
    };
    let mut ids = [0; BLOCK_STORAGE_SIZE];
    storage.copy_to(&mut ids);
    let Palette::List(states) = section.palette() else {
        return write_states(data, &ids);
    };
    // The states only have to be looked at once for each number
    let mut known = vec![None; states.len() + 1];
    let mut palette = Vec::new();
    let ids = ids.map(|id| {
        // Everything outside of the palette is air
        let id = usize::try_from(id).map_or(states.len(), |id| id.min(states.len()));
        *known[id].get_or_insert_with(|| {
            let state = states.get(id).copied().unwrap_or(AIR);
            // Servers can send the same state twice
            let index = palette.iter().position(|it| *it == state).unwrap_or(palette.len());
            if index == palette.len() {
                palette.push(state);
            }
            index as u16
        })
    });
    write_ids(data, &palette, &ids);
}

fn write_states(data: &mut Vec<u8>, states: &[i32; BLOCK_STORAGE_SIZE]) {
    let mut known = HashMap::<i32, u16>::new();
    let mut palette = Vec::new();
    let ids = states.map(|state| {
        *known.entry(state).or_insert_with(|| {
            palette.push(state);
            palette.len() as u16 - 1
        })
    });
    write_ids(data, &palette, &ids);
}

/// The palette has the states in the order in which they appear, and nothing else
fn write_ids(data: &mut Vec<u8>, palette: &[i32], ids: &[u16; BLOCK_STORAGE_SIZE]) {
    if let [state] = palette {
        return write_uniform(data, *state);
    }
    let mut section = Vec::new();
    write_number(&mut section, palette.len() as u32);
    palette.iter().for_each(|state| write_number(&mut section, *state as u32));
    section.extend(pack(ids, palette.len()));
    write_number(data, section.len() as u32);
    data.extend(section);
}

/// 7 bits in each byte, the lowest first
fn write_number(data: &mut Vec<u8>, mut number: u32) {
    while number >= 0x80 {
        data.push(number as u8 | 0x80);
        number >>= 7;
    }
    data.push(number as u8);
}

fn read_number(data: &mut &[u8]) -> u32 {
    let mut number = 0;
    for index in 0.. {
        let (byte, rest) = data.split_first().expect("the number ends");
        *data = rest;
        number |= u32::from(byte & 0x7F) << (7 * index);
        if byte & 0x80 == 0 {
            break;
        }
    }
    number
}

static KNOWN: LazyLock<Mutex<KnownChunks>> = LazyLock::new(Mutex::default);

/// All chunks that a player has, so that others can share them. This doesn't keep their data, which
/// is an allocation of its own for that reason.
struct KnownChunks {
    /// By the hash of what the server has sent
    by_source: HashMap<u128, Weak<PackedChunk>>,
    /// By the hash of the packed data
    by_data: HashMap<u64, Weak<PackedChunk>>,
    hasher: DefaultHashBuilder,
    /// With this many it is time to forget the ones that nobody has anymore
    clean_up_at: usize,
}

const FEW_CHUNKS: usize = 1024;

impl Default for KnownChunks {
    fn default() -> Self {
        Self {
            by_source: HashMap::new(),
            by_data: HashMap::new(),
            hasher: DefaultHashBuilder::default(),
            clean_up_at: FEW_CHUNKS,
        }
    }
}

impl KnownChunks {
    /// Only what is remembered about them, their blocks are gone with the last player
    fn forget_unused(&mut self) {
        self.by_source.retain(|_, chunk| chunk.strong_count() > 0);
        self.by_data.retain(|_, chunk| chunk.strong_count() > 0);
        // A server can send the same blocks as other bytes again and again
        if self.by_source.len() > 2 * self.by_data.len() + FEW_CHUNKS {
            self.by_source.clear();
        }
        self.by_source.shrink_to(FEW_CHUNKS);
        self.by_data.shrink_to(FEW_CHUNKS);
        self.clean_up_at = (self.by_source.len().max(self.by_data.len()) * 2).max(FEW_CHUNKS);
    }

    /// The chunk with this data that somebody has, or a new one
    fn share(&mut self, data: Vec<u8>) -> Arc<PackedChunk> {
        if self.by_source.len().max(self.by_data.len()) >= self.clean_up_at {
            self.forget_unused();
        }
        let hash = self.hasher.hash_one(&data);
        let entry = self.by_data.entry(hash);
        if let Entry::Occupied(known) = &entry {
            if let Some(chunk) = known.get().upgrade().filter(|chunk| *chunk.data == *data) {
                return chunk;
            }
        }
        let chunk = Arc::new(PackedChunk { data: data.into(), unpacked: Mutex::default() });
        entry.insert(Arc::downgrade(&chunk));
        chunk
    }
}

#[cfg(test)]
mod tests {
    use rand::rngs::StdRng;
    use rand::{Rng, SeedableRng};

    use super::*;

    const REGISTRY_SIZE: usize = 30_000;

    fn position(index: usize) -> (usize, usize, usize) {
        (index & 0xF, index >> 8, index >> 4 & 0xF)
    }

    fn block(chunk: &PackedChunk, section: usize, index: usize) -> i32 {
        chunk.section(section).map_or_else(|uniform| uniform, |section| section.get(index))
    }

    /// Sections with 1, 2 and more blocks, up to so many that there is no palette
    fn sections(random: &mut StdRng) -> Vec<DataPalette> {
        let mut section = |count: i32| {
            let mut section = DataPalette::create_for_block_state(random.gen_range(0..100), REGISTRY_SIZE);
            for index in 0..BLOCK_STORAGE_SIZE {
                if count > 1 && random.gen_bool(0.3) {
                    let (x, y, z) = position(index);
                    section.set(x, y, z, 100 + random.gen_range(1..count) * 7);
                }
            }
            section
        };
        [1, 2, 5, 40, 1, 300, 2000].map(&mut section).into()
    }

    #[test]
    fn every_block_is_the_one_that_was_sent() {
        let sections = sections(&mut StdRng::seed_from_u64(1));
        let chunk = PackedChunk::new(&sections);
        for (number, section) in sections.iter().enumerate() {
            assert!(chunk.has_section(number));
            for index in 0..BLOCK_STORAGE_SIZE {
                let (x, y, z) = position(index);
                assert_eq!(block(&chunk, number, index), section.get(x, y, z), "{number} {index}");
            }
        }
        assert!(!chunk.has_section(sections.len()));
        assert_eq!(block(&chunk, sections.len(), 0), AIR);
    }

    #[test]
    fn changes_leave_the_original_as_it_was() {
        let mut random = StdRng::seed_from_u64(2);
        let mut sections = sections(&mut random);
        let original = PackedChunk::new(&sections);
        let copies = sections.clone();
        let mut changes = BTreeMap::new();
        for _ in 0..500 {
            let (section, index) = (random.gen_range(0..6), random.gen_range(0..BLOCK_STORAGE_SIZE));
            let (x, y, z) = position(index);
            let state = random.gen_range(0..REGISTRY_SIZE as i32);
            changes.insert(index_in_chunk(section, x, y, z), state);
            sections[section].set(x, y, z, state);
        }
        let changed = original.with_changes(&changes);
        for (chunk, sections) in [(&original, &copies), (&changed, &sections)] {
            for (number, section) in sections.iter().enumerate() {
                for index in 0..BLOCK_STORAGE_SIZE {
                    let (x, y, z) = position(index);
                    assert_eq!(block(chunk, number, index), section.get(x, y, z));
                }
            }
        }
        // It doesn't matter how a chunk came to its blocks
        assert!(Arc::ptr_eq(&changed, &PackedChunk::new(&sections)));
    }

    #[test]
    fn blocks_are_shared_no_matter_how_they_are_sent() {
        let section = |palette: &[i32], ids: [i32; 3]| {
            let mut storage = BitStorage::new(4, BLOCK_STORAGE_SIZE);
            ids.iter().enumerate().for_each(|(index, id)| storage.set(index, *id));
            let palette = Palette::List(palette.into());
            DataPalette::new(palette, Some(storage), geyserite_protocol_java::data::PaletteType::BlockState, REGISTRY_SIZE)
        };
        let one = PackedChunk::new(&[section(&[50, 60, 70], [1, 2, 0])]);
        // In another order, with one that isn't there and one twice
        let other = PackedChunk::new(&[section(&[50, 70, 80, 60, 60], [3, 1, 0])]);
        assert!(Arc::ptr_eq(&one, &other));
        assert_eq!([0, 1, 2].map(|index| block(&one, 0, index)), [60, 70, 50]);
        // What isn't in the palette is air, and only one block is left
        let air = PackedChunk::new(&[section(&[0, 5], [9, 0, 12])]);
        assert_eq!(air.section(0).unwrap_err(), AIR);
    }

    #[test]
    fn chunks_of_the_same_bytes_are_only_packed_once() {
        let uniform = |state| [DataPalette::create_for_block_state(state, REGISTRY_SIZE)];
        let one = PackedChunk::from_network(b"chunk 1", &uniform(201));
        // The blocks aren't even looked at
        assert!(Arc::ptr_eq(&one, &PackedChunk::from_network(b"chunk 1", &uniform(202))));
        assert!(!Arc::ptr_eq(&one, &PackedChunk::from_network(b"chunk 2", &uniform(202))));
        drop(one);
        let new = PackedChunk::from_network(b"chunk 1", &uniform(202));
        assert_eq!(block(&new, 0, 0), 202);
    }

    #[test]
    fn sections_are_unpacked_as_long_as_somebody_reads_them() {
        let chunk = PackedChunk::new(&sections(&mut StdRng::seed_from_u64(3)));
        let section = chunk.section(1).unwrap();
        assert!(Arc::ptr_eq(&section, &chunk.section(1).unwrap()));
        assert_eq!(chunk.unpacked.lock().len(), 1);
        let weak = Arc::downgrade(&section);
        drop(section);
        assert!(weak.upgrade().is_none());
        // The next one cleans up
        let _section = chunk.section(2).unwrap();
        assert_eq!(chunk.unpacked.lock().len(), 1);
    }

    #[test]
    fn chunks_are_forgotten_with_their_last_player() {
        let mut known = KnownChunks::default();
        let kept: Vec<_> = (0..10).map(|number| known.share(vec![0, number])).collect();
        for number in 0..FEW_CHUNKS as u32 * 3 {
            known.share([number.to_le_bytes(), [1; 4]].concat());
        }
        assert!(known.by_data.len() <= FEW_CHUNKS);
        known.forget_unused();
        assert_eq!(known.by_data.len(), kept.len());
        for (number, chunk) in kept.iter().enumerate() {
            assert!(Arc::ptr_eq(chunk, &known.share(vec![0, number as u8])));
        }
    }
}
