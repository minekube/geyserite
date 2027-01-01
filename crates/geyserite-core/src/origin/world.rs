//! What the client has to get again after its 0/0 moved, and the session doesn't keep otherwise
//!
//! No Java counterpart: Geyser always shows the client the real positions.

use std::collections::BTreeMap;
use std::ops::Range;

use bytes::{Buf, BufMut, Bytes, BytesMut};
use geyserite_protocol_java::data::chunk::{BitStorage, DataPalette};
use geyserite_protocol_java::data::{BlockEntityInfo, BlockEntityType, PaletteType};
use geyserite_protocol_java::packet::write_varint;
use geyserite_protocol_java::packets::clientbound::{
    BlockChangeEntry, ClientboundBlockEntityDataPacket, ClientboundLevelChunkWithLightPacket,
    ClientboundSetDefaultSpawnPositionPacket, ClientboundSetEntityDataPacket, EntityMetadataEntry, EntityMetadataValue,
    GlobalPos,
};
use hashbrown::HashMap;

use super::java::{shift_height, shift_metadata};
use super::Shift;
use crate::level::block::BlockState;
use crate::level::chunk::{PackedChunk, SectionBlocks, BLOCK_STORAGE_SIZE};

/// Every position is where the client has it
#[derive(Default)]
pub struct World {
    chunks: HashMap<(i32, i32), ChunkExtras>,
    /// Whether the offset can move in this world. Otherwise nothing comes again, and only the few things that the
    /// server tells once for each world are remembered.
    pub is_kept: bool,
    pub spawn: Option<ClientboundSetDefaultSpawnPositionPacket>,
    pub last_death: Option<GlobalPos>,
    /// The metadata that has a position, by the id of the entity and of the metadata
    metadata: BTreeMap<i32, BTreeMap<u8, EntityMetadataEntry>>,
}

/// What a chunk has besides its blocks, which are in the chunk cache
#[derive(Default)]
struct ChunkExtras {
    /// The biomes of all sections as the server has sent them, mostly two bytes for each. Before them is how many sections
    /// on top of each other have them, as those of a tall world mostly are the same.
    biomes: Box<[u8]>,
    /// Only those with data, by their place as in [`BlockEntityInfo`]. The others follow from the blocks.
    block_entities: HashMap<(u8, i16, u8), BlockEntityInfo>,
}

impl ChunkExtras {
    fn shift(mut self, by: Shift) -> Self {
        if by.sections() != 0 {
            let block_entities = std::mem::take(&mut self.block_entities).into_values().map(|mut it| {
                shift_height(by, &mut it.y);
                ((it.x, it.y, it.z), it)
            });
            self.block_entities = block_entities.collect();
        }
        self
    }
}

impl World {
    #[cfg(test)]
    pub fn has_chunks(&self) -> bool {
        !self.chunks.is_empty()
    }

    pub fn chunk_loaded(&mut self, packet: &ClientboundLevelChunkWithLightPacket) {
        if !self.is_kept {
            return;
        }
        let mut biomes: Vec<u8> = Vec::new();
        let mut last: Option<(Bytes, usize)> = None;
        let mut data = Bytes::copy_from_slice(&packet.chunk_data);
        while let Some(section) = next_biomes(&mut data) {
            match &last {
                Some((below, count)) if *below == section && biomes[*count] < u8::MAX => biomes[*count] += 1,
                _ => {
                    let count = biomes.len();
                    biomes.push(1);
                    biomes.extend_from_slice(&section);
                    last = Some((section, count));
                }
            }
        }
        let with_data = packet.block_entities.iter().filter(|it| it.nbt.is_some());
        let block_entities = with_data.map(|it| ((it.x, it.y, it.z), it.clone())).collect();
        self.chunks.insert((packet.x, packet.z), ChunkExtras { biomes: biomes.into(), block_entities });
    }

    pub fn chunk_forgotten(&mut self, position: (i32, i32)) {
        self.chunks.remove(&position);
    }

    pub fn block_changed(&mut self, change: &BlockChangeEntry) {
        let (chunk, place) = place_in_chunk((change.position.x, change.position.y, change.position.z));
        let Some(extras) = self.chunks.get_mut(&chunk) else { return };
        // As in Java, a block of the same kind keeps it
        let kept = extras.block_entities.get(&place).and_then(|it| it.block_entity_type);
        if kept.is_some() && kept != block_entity_type(change.block) {
            extras.block_entities.remove(&place);
        }
    }

    pub fn block_entity_changed(&mut self, packet: &ClientboundBlockEntityDataPacket) {
        let (chunk, place) = place_in_chunk((packet.position.x, packet.position.y, packet.position.z));
        let Some(extras) = self.chunks.get_mut(&chunk) else { return };
        let block_entity_type = BlockEntityType::from_id(packet.block_entity_type);
        if packet.nbt.is_none() || block_entity_type.is_none() {
            extras.block_entities.remove(&place);
            return;
        }
        let (x, y, z) = place;
        extras.block_entities.insert(place, BlockEntityInfo { x, y, z, block_entity_type, nbt: packet.nbt.clone() });
    }

    pub fn metadata_changed(&mut self, packet: &ClientboundSetEntityDataPacket) {
        use EntityMetadataValue as Value;
        if !self.is_kept {
            return;
        }
        for entry in &packet.metadata {
            match &entry.value {
                Value::BlockPos(_) | Value::OptionalBlockPos(Some(_)) | Value::OptionalGlobalPos(Some(_)) => {
                    self.metadata.entry(packet.entity_id).or_default().insert(entry.id, entry.clone());
                }
                Value::OptionalBlockPos(None) | Value::OptionalGlobalPos(None) => {
                    if let Some(known) = self.metadata.get_mut(&packet.entity_id) {
                        known.remove(&entry.id);
                    }
                }
                _ => {}
            }
        }
    }

    pub fn entities_removed(&mut self, ids: &[i32]) {
        for id in ids {
            self.metadata.remove(id);
        }
    }

    /// The player goes to another world. The spawn and the last death have their own packets there.
    pub fn clear(&mut self) {
        self.chunks = HashMap::new();
        self.metadata.clear();
    }

    /// The offset doesn't move anymore in this world
    pub fn stop_keeping(&mut self) {
        self.is_kept = false;
        self.clear();
    }

    pub fn shift(&mut self, by: Shift) {
        let chunks = std::mem::take(&mut self.chunks).into_iter();
        self.chunks = chunks.map(|(at, extras)| (by.chunk(at), extras.shift(by))).collect();
        for position in self.spawn.iter_mut().map(|it| &mut it.global_pos).chain(&mut self.last_death) {
            by.move_block(&mut position.position);
        }
        self.metadata.values_mut().flat_map(BTreeMap::values_mut).for_each(|entry| shift_metadata(by, entry));
    }

    /// The packets that tell the positions in the metadata of all entities again
    pub fn metadata(&self) -> Vec<ClientboundSetEntityDataPacket> {
        let packet = |(id, entries): (&i32, &BTreeMap<u8, EntityMetadataEntry>)| ClientboundSetEntityDataPacket {
            entity_id: *id,
            metadata: entries.values().cloned().collect(),
        };
        self.metadata.iter().filter(|(_, entries)| !entries.is_empty()).map(packet).collect()
    }

    /// The packet with which the server would send these sections of a chunk now. `min_y` is the lowest one that the chunk
    /// has.
    pub fn chunk(
        &self,
        (x, z): (i32, i32),
        blocks: &PackedChunk,
        min_y: i32,
        sections: Range<i32>,
    ) -> ClientboundLevelChunkWithLightPacket {
        let extras = self.chunks.get(&(x, z));
        let mut data = BytesMut::new();
        let mut block_entities = Vec::new();
        let below = (sections.start - min_y) as usize;
        let mut biomes = each_biomes(extras.map_or(&[], |it| &it.biomes)).skip(below);
        for (section_y, blocks) in sections.clone().zip(blocks.sections(below, sections.len())) {
            write_blocks(&mut data, &blocks);
            match biomes.next() {
                Some(biomes) => data.put_slice(&biomes),
                None => data.put_slice(&[0, 0]),
            }
            add_block_entities(&mut block_entities, extras, &blocks, section_y);
        }
        ClientboundLevelChunkWithLightPacket {
            x,
            z,
            chunk_data: data.to_vec(),
            heightmaps: Default::default(),
            block_entities,
            light_data: Default::default(),
        }
    }
}

/// The biomes of the next section of a chunk. Skips its blocks.
fn next_biomes(data: &mut Bytes) -> Option<Bytes> {
    const COUNTS: usize = 4;
    if data.len() < COUNTS {
        return None;
    }
    _ = data.split_to(COUNTS);
    take_palette(data, PaletteType::BlockState)?;
    take_palette(data, PaletteType::Biome)
}

/// The biomes of every section, from [`ChunkExtras`]
fn each_biomes(stored: &[u8]) -> impl Iterator<Item = Bytes> {
    let mut stored = Bytes::copy_from_slice(stored);
    let same = move || {
        let count = stored.try_get_u8().ok()?;
        Some(std::iter::repeat_n(take_palette(&mut stored, PaletteType::Biome)?, count.into()))
    };
    std::iter::from_fn(same).flatten()
}

/// The bytes of a palette and what follows it
fn take_palette(data: &mut Bytes, palette_type: PaletteType) -> Option<Bytes> {
    let start = data.clone();
    // How many there can be only matters for changes
    DataPalette::read(data, palette_type, 1).ok()?;
    Some(start.slice(..start.len() - data.len()))
}

/// The most entries for which Java uses a palette for blocks
const MAX_PALETTE_BITS: u32 = 8;

fn write_blocks(data: &mut BytesMut, blocks: &SectionBlocks) {
    let count = match blocks {
        SectionBlocks::Uniform(state) => i16::from(!is_air(*state)) * BLOCK_STORAGE_SIZE as i16,
        SectionBlocks::Mixed { palette, ids } => {
            ids.iter().filter(|id| !is_air(palette[usize::from(**id)])).count() as i16
        }
    };
    data.put_i16(count);
    data.put_i16(0);
    let (palette, ids) = match blocks {
        SectionBlocks::Uniform(state) => {
            data.put_u8(0);
            return write_varint(data, *state);
        }
        SectionBlocks::Mixed { palette, ids } => (palette, ids),
    };
    let bits = (usize::BITS - (palette.len() - 1).leading_zeros()).max(4);
    let storage = if bits <= MAX_PALETTE_BITS {
        data.put_u8(bits as u8);
        write_varint(data, palette.len() as i32);
        palette.iter().for_each(|state| write_varint(data, *state));
        BitStorage::from_values(bits as u8, ids.as_slice())
    } else {
        // Without a palette, and wide enough for every state
        const BITS: u8 = u16::BITS as u8;
        data.put_u8(BITS);
        BitStorage::from_values(BITS, &ids.map(|id| palette[usize::from(id)] as u16))
    };
    storage.data().iter().for_each(|word| data.put_i64(*word));
}

/// All that belong to the blocks of a section. The server sends those without data too.
fn add_block_entities(
    all: &mut Vec<BlockEntityInfo>,
    extras: Option<&ChunkExtras>,
    blocks: &SectionBlocks,
    section_y: i32,
) {
    let mut add = |index: usize, block_entity_type: BlockEntityType| {
        let (x, z) = ((index & 0xF) as u8, (index >> 4 & 0xF) as u8);
        let y = ((section_y << 4) + (index >> 8) as i32) as i16;
        let known = extras.and_then(|it| it.block_entities.get(&(x, y, z)));
        let nbt = known.filter(|it| it.block_entity_type == Some(block_entity_type)).and_then(|it| it.nbt.clone());
        all.push(BlockEntityInfo { x, y, z, block_entity_type: Some(block_entity_type), nbt });
    };
    match blocks {
        SectionBlocks::Uniform(state) => {
            if let Some(block_entity_type) = block_entity_type(*state) {
                (0..BLOCK_STORAGE_SIZE).for_each(|index| add(index, block_entity_type));
            }
        }
        SectionBlocks::Mixed { palette, ids } => {
            let types: Vec<_> = palette.iter().map(|state| block_entity_type(*state)).collect();
            if types.iter().all(Option::is_none) {
                return;
            }
            for (index, id) in ids.iter().enumerate() {
                if let Some(block_entity_type) = types[usize::from(*id)] {
                    add(index, block_entity_type);
                }
            }
        }
    }
}

/// Only matters for sections with nothing else, and those of cave air are as empty for the client
fn is_air(state: i32) -> bool {
    state == 0
}

fn block_entity_type(state: i32) -> Option<BlockEntityType> {
    BlockState::from_java_id(state).block()?.block_entity_type()
}

fn place_in_chunk((x, y, z): (i32, i32, i32)) -> ((i32, i32), (u8, i16, u8)) {
    ((x >> 4, z >> 4), ((x & 0xF) as u8, y as i16, (z & 0xF) as u8))
}
