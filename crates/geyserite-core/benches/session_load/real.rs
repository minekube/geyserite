//! Chunks of a real world, out of the region files of a Java server
//!
//! Made up chunks are either too simple or can't be packed, and then the memory they need says nothing. The light and
//! the heights come from the files too, as packets that wait are as big as they are. Only the few block entities (one
//! for every fifth chunk of such a world) are left out.

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::OnceLock;

use anyhow::{ensure, Context, Result};
use bytes::{BufMut, Bytes, BytesMut};
use geyserite_core::level::block::java_block::JavaBlock;
use geyserite_core::level::block::BlockState;
use geyserite_protocol_java::data::chunk::{BitStorage, ChunkSection};
use geyserite_protocol_java::data::level::{HeightmapTypes, LightUpdateData};
use geyserite_protocol_java::packet::write_varint;
use geyserite_protocol_java::packets::clientbound::ClientboundLevelChunkWithLightPacket;
use valence_nbt::{Compound, List, Value};

const SECTIONS: i32 = 24;
const LOWEST: i32 = -4;
const BLOCKS: usize = 4096;
/// Four bits for each block
const LIGHT_BYTES: usize = BLOCKS / 2;
const COLUMNS: usize = 256;
/// The heights that a server sends
const HEIGHTS: [(&str, HeightmapTypes); 3] = [
    ("WORLD_SURFACE", HeightmapTypes::WorldSurface),
    ("MOTION_BLOCKING", HeightmapTypes::MotionBlocking),
    ("MOTION_BLOCKING_NO_LEAVES", HeightmapTypes::MotionBlockingNoLeaves),
];
/// How many ways there are to turn and mirror a chunk
const TURNS: usize = 8;

static CHUNKS: OnceLock<Vec<Chunk>> = OnceLock::new();

struct Chunk {
    sections: Vec<Option<Section>>,
    sky_light: Light,
    block_light: Light,
    heights: Vec<(HeightmapTypes, BitStorage)>,
}

/// One more section below and above the blocks. The ones without anything are dark.
struct Light(Vec<Option<Box<[u8]>>>);

struct Section {
    /// The states of Java
    palette: Vec<i32>,
    /// Which of them each block is
    blocks: Box<[u16]>,
    /// The kinds of biomes and where they are, as the server sends it
    biomes: Vec<u8>,
}

/// From now on all chunks are the ones of this folder. Returns how many there are.
pub fn load(folder: &Path) -> Result<usize> {
    let mut states = HashMap::new();
    let mut chunks = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(folder)?
        .map(|file| Ok(file?.path()))
        .collect::<Result<_>>()?;
    files.sort();
    for file in files
        .iter()
        .filter(|file| file.extension().is_some_and(|it| it == "mca"))
    {
        let region = std::fs::read(file)?;
        for place in region.get(..4096).unwrap_or_default().as_chunks::<4>().0 {
            // Three bytes say where it is, in blocks of 4096 bytes
            let start = u32::from_be_bytes([0, place[0], place[1], place[2]]) as usize * 4096;
            if start == 0 {
                continue;
            }
            let length = u32::from_be_bytes(region[start..start + 4].try_into()?) as usize;
            ensure!(
                region[start + 4] == 2,
                "{} is not compressed with zlib",
                file.display()
            );
            let mut nbt = Vec::new();
            flate2::read::ZlibDecoder::new(&region[start + 5..start + 4 + length])
                .read_to_end(&mut nbt)?;
            let (chunk, _) = valence_nbt::from_binary::<String>(&mut nbt.as_slice())?;
            // The others are not finished yet, no player has ever seen them
            if chunk.get("status") == Some(&Value::String("minecraft:full".into())) {
                chunks.push(
                    Chunk::read(&chunk, &mut states)
                        .with_context(|| format!("in {}", file.display()))?,
                );
            }
        }
    }
    ensure!(
        !chunks.is_empty(),
        "no finished chunks in {}",
        folder.display()
    );
    let count = CHUNKS.get_or_init(|| chunks).len();
    for index in 0..count {
        let mut data = Bytes::from(packet(0, 0, index, index % TURNS, 0).chunk_data);
        for _ in 0..SECTIONS {
            ChunkSection::read(&mut data, JavaBlock::total_states(), 256)?;
        }
        ensure!(data.is_empty(), "{} bytes too many in a chunk", data.len());
    }
    Ok(count)
}

/// The chunk at this place, or nothing without a world.
///
/// There are more places than chunks, so they come again turned or mirrored. One block is different everywhere, so
/// that no two places are the same.
pub fn chunk(x: i32, z: i32) -> Option<ClientboundLevelChunkWithLightPacket> {
    let count = CHUNKS.get()?.len();
    // The worlds of the memory test are 100 chunks apart, but nobody walks that far
    let (world, x_in_world) = ((x + 8).div_euclid(100), (x + 8).rem_euclid(100));
    let place =
        (world * 57 * 17 + x_in_world * 17 + z + 8).rem_euclid((count * TURNS) as i32) as usize;
    let mark = (x as u32).wrapping_mul(0x9E37_79B9) ^ (z as u32).wrapping_mul(0x85EB_CA6B);
    Some(packet(x, z, place % count, place / count, mark))
}

/// Only with the chunks of a world
fn packet(
    x: i32,
    z: i32,
    index: usize,
    turn: usize,
    mark: u32,
) -> ClientboundLevelChunkWithLightPacket {
    let chunk = &CHUNKS.get().expect("the chunks of a world")[index];
    let mut data = BytesMut::new();
    for (index, section) in chunk.sections.iter().enumerate() {
        match section {
            Some(section) => section.write(&mut data, turn, (index == 1).then_some(mark)),
            // Air in one biome
            None => data.put_slice(&[0, 0, 0, 0, 0, 0, 0, 0]),
        }
    }
    let (sky_light_mask, empty_sky_light_mask, sky_light) = chunk.sky_light.turned(turn);
    let (block_light_mask, empty_block_light_mask, block_light) = chunk.block_light.turned(turn);
    ClientboundLevelChunkWithLightPacket {
        x,
        z,
        chunk_data: data.to_vec(),
        heightmaps: chunk
            .heights
            .iter()
            .map(|(kind, heights)| {
                let mut turned = BitStorage::new(heights.bits_per_entry(), COLUMNS);
                (0..COLUMNS).for_each(|it| turned.set(turn_index(it, turn), heights.get(it)));
                (*kind, turned.data().to_vec())
            })
            .collect(),
        block_entities: Vec::new(),
        light_data: LightUpdateData::new(
            sky_light_mask,
            block_light_mask,
            empty_sky_light_mask,
            empty_block_light_mask,
            sky_light,
            block_light,
        ),
    }
}

/// Where a block or a column is when its chunk is turned
fn turn_index(index: usize, turn: usize) -> usize {
    let (mut x, y, mut z) = (index & 15, index >> 8, index >> 4 & 15);
    if turn & 1 != 0 {
        x = 15 - x;
    }
    if turn & 2 != 0 {
        z = 15 - z;
    }
    if turn & 4 != 0 {
        (x, z) = (z, x);
    }
    y << 8 | z << 4 | x
}

impl Light {
    fn new() -> Self {
        Self(vec![None; SECTIONS as usize + 2])
    }

    fn add(&mut self, y: i8, light: Option<&Value>) -> Result<()> {
        let Some(Value::ByteArray(light)) = light else {
            return Ok(());
        };
        ensure!(light.len() == LIGHT_BYTES, "{} bytes of light", light.len());
        if let Some(section) = usize::try_from(i32::from(y) - LOWEST + 1)
            .ok()
            .and_then(|index| self.0.get_mut(index))
        {
            *section = Some(light.iter().map(|byte| *byte as u8).collect());
        }
        Ok(())
    }

    /// Which sections have light, which ones have none, and the light
    fn turned(&self, turn: usize) -> (Vec<u8>, Vec<u8>, Vec<Vec<u8>>) {
        let has_light = (0..self.0.len())
            .filter(|index| self.0[*index].is_some())
            .fold(0u32, |mask, index| mask | 1 << index);
        let has_none = !has_light & ((1 << self.0.len()) - 1);
        let light = self.0.iter().flatten().map(|light| {
            let mut turned = vec![0; LIGHT_BYTES];
            for index in 0..BLOCKS {
                let to = turn_index(index, turn);
                turned[to / 2] |= (light[index / 2] >> (index % 2 * 4) & 15) << (to % 2 * 4);
            }
            turned
        });
        (
            has_light.to_le_bytes().to_vec(),
            has_none.to_le_bytes().to_vec(),
            light.collect(),
        )
    }
}

impl Chunk {
    fn read(chunk: &Compound, states: &mut HashMap<String, i32>) -> Result<Self> {
        let Some(Value::List(List::Compound(sections))) = chunk.get("sections") else {
            anyhow::bail!("no sections")
        };
        let mut all: Vec<Option<Section>> = (0..SECTIONS).map(|_| None).collect();
        let (mut sky_light, mut block_light) = (Light::new(), Light::new());
        for section in sections {
            let Some(Value::Byte(y)) = section.get("Y") else {
                anyhow::bail!("a section without a height")
            };
            sky_light.add(*y, section.get("SkyLight"))?;
            block_light.add(*y, section.get("BlockLight"))?;
            // There is one more above and below with only light
            let Some(place) = usize::try_from(i32::from(*y) - LOWEST)
                .ok()
                .and_then(|index| all.get_mut(index))
            else {
                continue;
            };
            if section.contains_key("block_states") {
                *place = Some(Section::read(section, states)?);
            }
        }
        let Some(Value::Compound(maps)) = chunk.get("Heightmaps") else {
            anyhow::bail!("no heights")
        };
        let heights = HEIGHTS.iter().map(|(name, kind)| match maps.get(*name) {
            // Nine bits are enough for 384 blocks
            Some(Value::LongArray(longs)) => {
                Ok((*kind, BitStorage::with_data(9, COLUMNS, longs.clone())))
            }
            other => anyhow::bail!("the heights {name} are {other:?}"),
        });
        Ok(Self {
            heights: heights.collect::<Result<_>>()?,
            sections: all,
            sky_light,
            block_light,
        })
    }
}

impl Section {
    fn read(section: &Compound, states: &mut HashMap<String, i32>) -> Result<Self> {
        let part = |name: &str| match section.get(name) {
            Some(Value::Compound(part)) => Ok(part),
            other => anyhow::bail!("{name} is {other:?}"),
        };
        let longs = |part: &Compound| match part.get("data") {
            Some(Value::LongArray(longs)) => longs.clone(),
            _ => Vec::new(),
        };
        let block_states = part("block_states")?;
        let palette: Vec<(&String, Option<&Compound>)> = match block_states.get("palette") {
            Some(Value::List(List::String(names))) => {
                names.iter().map(|name| (name, None)).collect()
            }
            Some(Value::List(List::Compound(blocks))) => blocks
                .iter()
                .map(
                    |block| match (block.get("id"), block.get("properties"), block.get("")) {
                        (Some(Value::String(name)), Some(Value::Compound(properties)), None) => {
                            Ok((name, Some(properties)))
                        }
                        // A list has only one kind of values, so the names are wrapped if there are others with properties
                        (None, None, Some(Value::String(name))) => Ok((name, None)),
                        _ => anyhow::bail!("{block:?} is no block"),
                    },
                )
                .collect::<Result<Vec<_>>>()?,
            other => anyhow::bail!("the palette is {other:?}"),
        };
        let palette = states_of(&palette, states)?;
        let blocks = match palette.len() {
            1 => vec![0; BLOCKS],
            size => {
                let storage =
                    BitStorage::with_data(bits(size).max(4) as u8, BLOCKS, longs(block_states));
                (0..BLOCKS).map(|index| storage.get(index) as u16).collect()
            }
        };

        let biomes = part("biomes")?;
        let Some(Value::List(List::String(names))) = biomes.get("palette") else {
            anyhow::bail!("no biomes")
        };
        let mut data = BytesMut::new();
        // Which ones doesn't matter, only how many there are and where
        let count = names.len();
        ensure!(
            count <= 256,
            "{count} biomes in a section need their real ids"
        );
        data.put_u8(bits(count) as u8);
        if count > 1 {
            write_varint(&mut data, count as i32);
        }
        (0..count as i32).for_each(|biome| write_varint(&mut data, biome));
        if count > 1 {
            // One for each block, packed as in the packet
            let storage = BitStorage::with_data(bits(count) as u8, BLOCKS, longs(biomes));
            storage.data().iter().for_each(|word| data.put_i64(*word));
        }
        Ok(Self {
            palette,
            blocks: blocks.into(),
            biomes: data.to_vec(),
        })
    }

    fn write(&self, data: &mut BytesMut, turn: usize, mark: Option<u32>) {
        let mut palette = self.palette.clone();
        let mut blocks = vec![0; BLOCKS];
        for (index, block) in self.blocks.iter().enumerate() {
            blocks[turn_index(index, turn)] = *block;
        }
        if let Some(mark) = mark {
            blocks[mark as usize % BLOCKS] = palette.len() as u16;
            palette.push(1 + (mark >> 12) as i32 % (JavaBlock::vanilla_states() as i32 - 1));
        }

        let is_air: Vec<bool> = palette.iter().map(|state| *state == 0).collect();
        data.put_i16(
            blocks
                .iter()
                .filter(|block| !is_air[**block as usize])
                .count() as i16,
        );
        data.put_i16(0);
        let global = palette.len() > 256;
        let size = match palette.len() {
            1 => 0,
            _ if global => bits(JavaBlock::total_states()),
            size => bits(size).max(4),
        };
        data.put_u8(size as u8);
        if size == 0 {
            write_varint(data, palette[0]);
        } else {
            if !global {
                write_varint(data, palette.len() as i32);
                palette.iter().for_each(|state| write_varint(data, *state));
            }
            let mut storage = BitStorage::new(size as u8, BLOCKS);
            for (index, block) in blocks.iter().enumerate() {
                storage.set(
                    index,
                    if global {
                        palette[*block as usize]
                    } else {
                        i32::from(*block)
                    },
                );
            }
            storage.data().iter().for_each(|word| data.put_i64(*word));
        }
        data.put_slice(&self.biomes);
    }
}

/// How many bits it takes to tell so many things apart
fn bits(count: usize) -> usize {
    (usize::BITS - (count - 1).leading_zeros()) as usize
}

/// The ids of the blocks, some of them with their properties
fn states_of(
    palette: &[(&String, Option<&Compound>)],
    known: &mut HashMap<String, i32>,
) -> Result<Vec<i32>> {
    let mut states = palette
        .iter()
        .map(|(name, properties)| {
            properties.map_or(Ok(None), |it| state(name, it, known).map(Some))
        })
        .collect::<Result<Vec<_>>>()?;
    for (index, (name, _)) in palette.iter().enumerate() {
        if states[index].is_none() {
            // It is in its default state, and nothing here tells which one that is. The others are all listed with their
            // properties, so it is one that isn't. Two different blocks must not become the same. Hardly any is in
            // water by default, only corals and the like, and those need a second layer.
            let free = |state: &BlockState| !states.contains(&Some(state.java_id()));
            let dry = |state: &BlockState| state.value("waterlogged") != Some("true");
            let block = block(name)?;
            let state = block.states().filter(dry).find(free);
            let state = state
                .or_else(|| block.states().find(free))
                .with_context(|| format!("{name} is there too often"))?;
            states[index] = Some(state.java_id());
        }
    }
    Ok(states.into_iter().flatten().collect())
}

/// The id of a block with its properties, as in `{id: "minecraft:furnace", properties: {facing: "west", lit: "true"}}`
fn state(name: &str, properties: &Compound, known: &mut HashMap<String, i32>) -> Result<i32> {
    let key = format!("{name}{properties:?}");
    if let Some(state) = known.get(&key) {
        return Ok(*state);
    }
    let has = |state: &BlockState, name: &str, value: &Value| matches!(value, Value::String(value) if state.value(name) == Some(value.as_str()));
    let state = block(name)?
        .states()
        .find(|state| {
            properties
                .iter()
                .all(|(name, value)| has(state, name, value))
        })
        .with_context(|| format!("{name} has no state {properties:?}"))?
        .java_id();
    known.insert(key, state);
    Ok(state)
}

fn block(name: &str) -> Result<&'static JavaBlock> {
    JavaBlock::by_identifier(name).with_context(|| format!("{name} is no block"))
}
