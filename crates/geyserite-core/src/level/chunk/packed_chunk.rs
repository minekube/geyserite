//! The blocks of the chunks that players see, which are nearly all of what they need memory for
//!
//! Blocks are only read one by one and nearly always in the same few sections, so they are packed.
//! Whoever gets the same chunk shares it, and a section is only unpacked while somebody reads it.
//!
//! No Java counterpart: Java keeps every chunk as the server has sent it, once for each player.

use std::sync::{Arc, LazyLock, Weak};

use geyserite_protocol_java::data::chunk::{BitStorage, DataPalette, Palette};
use hashbrown::HashMap;
use parking_lot::Mutex;

use super::packed_section::{pack, unpack};
use super::BLOCK_STORAGE_SIZE;
use crate::util::byte_store::{SourceHash, StoredBytes};

/// What isn't in the palette
const AIR: i32 = 0;

/// The sections of a chunk, which never change. A player only has a number of 4 bytes.
///
/// The sections are stored one after the other. Each of them starts with the number of its bytes
/// after that, or 0 if it consists of one block only, whose state follows. Otherwise the number of
/// different blocks follows, their states and what [`pack`] made of the blocks. All numbers are of
/// variable length.
///
/// The same blocks always are the same bytes, no matter how the server has sent them. So chunks are
/// equal if their blocks are.
///
/// If a broken disk has lost a chunk, it consists of air until somebody gets it again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedChunk(StoredBytes);

/// The place of a block in a chunk: its section, and then as in Java
pub fn index_in_chunk(section: usize, x: usize, y: usize, z: usize) -> u32 {
    (section << 12 | y << 8 | z << 4 | x) as u32
}

impl PackedChunk {
    pub fn new(sections: &[DataPalette]) -> Self {
        let mut data = Vec::new();
        for section in sections {
            write_section(&mut data, section);
        }
        Self(StoredBytes::new(&data))
    }

    /// The same for sections that were read from these bytes. Often another player got them before.
    pub fn from_network(bytes: &[u8], sections: &[DataPalette]) -> Self {
        let source = SourceHash::of(&[&[sections.len() as u8], bytes]);
        StoredBytes::from_source(source).map(Self).unwrap_or_else(|| {
            let chunk = Self::new(sections);
            chunk.0.set_source(source);
            chunk
        })
    }

    #[cfg(test)]
    pub(crate) fn lose(&self) {
        self.0.move_to_file();
        self.0.lose();
    }

    /// The same chunk with other blocks at some places, see [`index_in_chunk`]. They have to be in
    /// the order of their places.
    pub fn with_changes(&self, mut changes: &[(u32, i32)]) -> Self {
        let original = self.0.read().unwrap_or_else(|| {
            let sections = changes.last().map_or(0, |(index, _)| *index as usize / BLOCK_STORAGE_SIZE + 1);
            let mut air = Vec::new();
            (0..sections).for_each(|_| write_uniform(&mut air, AIR));
            air.into()
        });
        let mut data = Vec::with_capacity(original.len());
        for (index, section) in sections(&original).enumerate() {
            let first = index_in_chunk(index, 0, 0, 0);
            let end = changes.partition_point(|(index, _)| *index < first + BLOCK_STORAGE_SIZE as u32);
            let (inside, others) = changes.split_at(end);
            changes = others;
            if inside.is_empty() {
                section.copy_to(&mut data);
                continue;
            }
            let mut states = section.states();
            for (index, state) in inside {
                states[(index - first) as usize] = *state;
            }
            write_states(&mut data, &states);
        }
        Self(StoredBytes::new(&data))
    }

    /// The blocks of `count` sections from this one on, or nothing if a broken disk has lost them
    pub fn sections(&self, first: usize, count: usize) -> Vec<SectionBlocks> {
        let Some(data) = self.0.read() else { return Vec::new() };
        let blocks = sections(&data).skip(first).take(count).map(|section| match section {
            Section::Uniform(state) => SectionBlocks::Uniform(state),
            Section::Mixed(section) => {
                let (palette, ids) = read_mixed(section);
                SectionBlocks::Mixed { palette, ids: Box::new(ids) }
            }
        });
        blocks.collect()
    }

    /// Whether its sections can be read without waiting for the disk
    pub fn is_in_memory(&self) -> bool {
        self.0.is_in_memory()
    }

    #[cfg(test)]
    pub(crate) fn move_to_file(&self) {
        self.0.move_to_file();
    }

    /// The same number for the same blocks, see [`byte_store::sizes`]
    pub fn number(&self) -> u32 {
        self.0.number()
    }

    /// The section, or its block if it consists of one block only. `None` if a broken disk has lost the chunk:
    /// it is air then, but nobody may remember that, as it can come back at any time.
    pub fn section(&self, index: usize) -> Option<Result<Arc<UnpackedSection>, i32>> {
        let Ok(number) = u8::try_from(index) else { return Some(Err(AIR)) };
        let place = (self.0.number(), number);
        let known = UNPACKED.lock().get(&place).and_then(Weak::upgrade);
        if let Some(section) = known {
            return Some(Ok(section));
        }
        // This may wait for the disk
        let data = self.0.read()?;
        let section = match sections(&data).nth(index) {
            None => return Some(Err(AIR)),
            Some(Section::Uniform(state)) => return Some(Err(state)),
            Some(Section::Mixed(section)) => Arc::new(UnpackedSection::new(section, self.clone(), number)),
        };
        let mut unpacked = UNPACKED.lock();
        // Somebody else may have done the same meanwhile
        if let Some(faster) = unpacked.get(&place).and_then(Weak::upgrade) {
            drop(unpacked);
            return Some(Ok(faster));
        }
        unpacked.insert(place, Arc::downgrade(&section));
        Some(Ok(section))
    }
}

/// All blocks of a section
pub enum SectionBlocks {
    /// The section consists of one block only
    Uniform(i32),
    /// The different blocks, and which of them is at each index in Java's order
    Mixed { palette: Box<[i32]>, ids: Box<[u16; BLOCK_STORAGE_SIZE]> },
}

fn sections(mut rest: &[u8]) -> impl Iterator<Item = Section<'_>> {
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

/// The sections that somebody reads right now, by the number of the chunk and their index. Each of
/// them keeps its chunk, so that no other chunk gets the number.
static UNPACKED: LazyLock<Mutex<HashMap<Place, Weak<UnpackedSection>>>> = LazyLock::new(Mutex::default);

type Place = (u32, u8);

/// A section that is fast to read
#[derive(Debug)]
pub struct UnpackedSection {
    palette: Box<[i32]>,
    ids: BitStorage,
    chunk: PackedChunk,
    index: u8,
}

impl UnpackedSection {
    fn new(section: &[u8], chunk: PackedChunk, index: u8) -> Self {
        let (palette, ids) = read_mixed(section);
        let bits = usize::BITS - (palette.len() - 1).leading_zeros();
        Self { ids: BitStorage::from_values(bits as u8, &ids), palette, chunk, index }
    }

    /// The block at this index in Java's order
    pub fn get(&self, index: usize) -> i32 {
        self.palette[self.ids.get(index) as usize]
    }
}

impl Drop for UnpackedSection {
    fn drop(&mut self) {
        let mut unpacked = UNPACKED.lock();
        let place = (self.chunk.0.number(), self.index);
        // Somebody may have unpacked it again already
        if unpacked.get(&place).is_some_and(|section| section.strong_count() == 0) {
            unpacked.remove(&place);
        }
        if unpacked.capacity() > 1024 && unpacked.capacity() / 4 > unpacked.len() {
            unpacked.shrink_to_fit();
        }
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
        chunk.section(section).unwrap_or(Err(AIR)).map_or_else(|uniform| uniform, |section| section.get(index))
    }

    /// All of them, as reading them one by one unpacks the section every time
    fn blocks(chunk: &PackedChunk, section: usize) -> Vec<i32> {
        let section = chunk.section(section).unwrap_or(Err(AIR));
        let block = |index| section.as_ref().map_or_else(|uniform| *uniform, |section| section.get(index));
        (0..BLOCK_STORAGE_SIZE).map(block).collect()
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
            for (index, block) in blocks(&chunk, number).into_iter().enumerate() {
                let (x, y, z) = position(index);
                assert_eq!(block, section.get(x, y, z), "{number} {index}");
            }
        }
        assert_eq!(block(&chunk, sections.len(), 0), AIR);
    }

    #[test]
    fn changes_leave_the_original_as_it_was() {
        let mut random = StdRng::seed_from_u64(2);
        let mut sections = sections(&mut random);
        let original = PackedChunk::new(&sections);
        let copies = sections.clone();
        let mut changes = std::collections::BTreeMap::new();
        for _ in 0..500 {
            let (section, index) = (random.gen_range(0..6), random.gen_range(0..BLOCK_STORAGE_SIZE));
            let (x, y, z) = position(index);
            let state = random.gen_range(0..REGISTRY_SIZE as i32);
            changes.insert(index_in_chunk(section, x, y, z), state);
            sections[section].set(x, y, z, state);
        }
        let changed = original.with_changes(&changes.into_iter().collect::<Vec<_>>());
        for (chunk, sections) in [(&original, &copies), (&changed, &sections)] {
            for (number, section) in sections.iter().enumerate() {
                for (index, block) in blocks(chunk, number).into_iter().enumerate() {
                    let (x, y, z) = position(index);
                    assert_eq!(block, section.get(x, y, z));
                }
            }
        }
        // It doesn't matter how a chunk came to its blocks
        assert_eq!(changed, PackedChunk::new(&sections));
    }

    #[test]
    fn blocks_are_shared_no_matter_how_they_are_sent() {
        let section = |palette: &[i32], ids: [i32; 3]| {
            let mut storage = BitStorage::new(4, BLOCK_STORAGE_SIZE);
            ids.iter().enumerate().for_each(|(index, id)| storage.set(index, *id));
            let palette = Palette::List(palette.into());
            DataPalette::new(
                palette,
                Some(storage),
                geyserite_protocol_java::data::PaletteType::BlockState,
                REGISTRY_SIZE,
            )
        };
        let one = PackedChunk::new(&[section(&[50, 60, 70], [1, 2, 0])]);
        // In another order, with one that isn't there and one twice
        let other = PackedChunk::new(&[section(&[50, 70, 80, 60, 60], [3, 1, 0])]);
        assert_eq!(one, other);
        assert_eq!([0, 1, 2].map(|index| block(&one, 0, index)), [60, 70, 50]);
        // What isn't in the palette is air, and only one block is left
        let air = PackedChunk::new(&[section(&[0, 5], [9, 0, 12])]);
        assert_eq!(air.section(0).unwrap().unwrap_err(), AIR);
    }

    #[test]
    fn chunks_of_the_same_bytes_are_only_packed_once() {
        let uniform = |state| [DataPalette::create_for_block_state(state, REGISTRY_SIZE)];
        let one = PackedChunk::from_network(b"chunk 1", &uniform(201));
        // The blocks aren't even looked at
        assert_eq!(one, PackedChunk::from_network(b"chunk 1", &uniform(202)));
        assert_ne!(one, PackedChunk::from_network(b"chunk 2", &uniform(202)));
        drop(one);
        let new = PackedChunk::from_network(b"chunk 1", &uniform(202));
        assert_eq!(block(&new, 0, 0), 202);
    }

    #[test]
    fn sections_are_unpacked_as_long_as_somebody_reads_them() {
        let chunk = PackedChunk::new(&sections(&mut StdRng::seed_from_u64(3)));
        let is_known = |index| UNPACKED.lock().contains_key(&(chunk.0.number(), index));
        let section = chunk.section(1).unwrap().unwrap();
        // Another player reads the same one
        assert!(Arc::ptr_eq(&section, &chunk.clone().section(1).unwrap().unwrap()));
        assert!(is_known(1) && !is_known(2));
        drop(section);
        assert!(!is_known(1));
        assert_eq!(chunk.section(0).unwrap().unwrap_err(), block(&chunk, 0, 0));
    }

    #[test]
    fn a_section_belongs_to_its_chunk_no_matter_who_else_has_that() {
        let one = PackedChunk::new(&sections(&mut StdRng::seed_from_u64(4)));
        let number = one.0.number();
        let section = one.section(1).unwrap().unwrap();
        let blocks: Vec<_> = (0..BLOCK_STORAGE_SIZE).map(|index| section.get(index)).collect();
        drop(one);
        // The number is only free after the section is gone as well
        let others: Vec<_> =
            (5..10).map(|seed| PackedChunk::new(&sections(&mut StdRng::seed_from_u64(seed)))).collect();
        assert!(others.iter().all(|other| other.0.number() != number));
        assert!((0..BLOCK_STORAGE_SIZE).all(|index| section.get(index) == blocks[index]));
    }

    #[test]
    fn far_above_the_chunk_is_air() {
        let mut section = DataPalette::create_for_block_state(7, 30_000);
        section.set(0, 0, 0, 8);
        let chunk = PackedChunk::new(&[section]);
        // Somebody reads the lowest section meanwhile
        let _lowest = chunk.section(0).unwrap().unwrap();
        assert_eq!([1, 255, 256, 512].map(|index| chunk.section(index).unwrap().unwrap_err()), [AIR; 4]);
    }
}
