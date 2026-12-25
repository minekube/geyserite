//! Reads chunks the way the client does. A real client crashes or shows a hole where this fails.

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::LevelChunkPacket;
use bedrock_protocol_rs::types::nbt::read_network_nbt_compound_raw;
use bedrock_protocol_rs::types::VarIntRead;
use bytes::{Buf, Bytes};
use flate2::read::GzDecoder;

const BLOCKS: usize = 16 * 16 * 16;

/// Which part of the world a chunk of a dimension covers, in sections
#[derive(Debug, Clone, Copy)]
pub struct Height {
    pub lowest: i32,
    pub count: usize,
}

pub struct Section {
    blocks: Box<[u32]>,
}

pub struct Chunk {
    sections: HashMap<i32, Section>,
    /// Where they are and what they say, in network NBT
    pub block_entities: Vec<nbtx::NbtMap>,
}

impl Chunk {
    pub fn read(packet: &LevelChunkPacket, height: Height) -> Result<Self> {
        ensure!(!packet.request_sub_chunks && !packet.cache_enabled, "the client does not ask for sections here");
        let mut data = Bytes::from(packet.data.clone());
        ensure!(
            packet.sub_chunk_count as usize <= height.count,
            "{} sections, but the dimension only has {}",
            packet.sub_chunk_count,
            height.count
        );
        let mut sections = HashMap::new();
        for index in 0..packet.sub_chunk_count as i32 {
            let (y, section) = Section::read(&mut data).with_context(|| format!("section {index}"))?;
            ensure!(y == height.lowest + index, "section {index} says it is at {y}");
            sections.insert(y, section);
        }
        for index in 0..height.count {
            read_storage(&mut data, true).with_context(|| format!("biomes of section {index}"))?;
        }
        let border_blocks = data.try_get_u8().context("the border blocks")?;
        ensure!(border_blocks == 0, "{border_blocks} border blocks, which only Education Edition has");
        let mut block_entities = Vec::new();
        while data.has_remaining() {
            let index = block_entities.len();
            let raw = read_network_nbt_compound_raw(&mut data).with_context(|| format!("block entity {index}"))?;
            block_entities.push(read_nbt(&raw).with_context(|| format!("block entity {index}"))?);
        }
        Ok(Self { sections, block_entities })
    }

    /// The runtime id of a block, or nothing where the server sent no section
    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        Some(self.sections.get(&(y >> 4))?.blocks[index(x, y, z)])
    }

    pub fn set_block(&mut self, x: i32, y: i32, z: i32, block: u32) {
        let section = self.sections.entry(y >> 4);
        let section = section.or_insert_with(|| Section { blocks: vec![air(); BLOCKS].into() });
        section.blocks[index(x, y, z)] = block;
    }
}

fn index(x: i32, y: i32, z: i32) -> usize {
    ((x & 15) << 8 | (z & 15) << 4 | (y & 15)) as usize
}

impl Section {
    fn read(data: &mut Bytes) -> Result<(i32, Self)> {
        let version = data.try_get_u8()?;
        ensure!(version == 9, "version {version}");
        let layers = data.try_get_u8()?;
        let y = i32::from(data.try_get_i8()?);
        let mut blocks = vec![air(); BLOCKS].into_boxed_slice();
        for layer in 0..layers {
            let ids = read_storage(data, false).with_context(|| format!("layer {layer}"))?;
            if let Some(unknown) = ids.iter().find(|id| **id as usize >= palette().len()) {
                bail!("layer {layer} has the block {unknown}, but there are only {}", palette().len());
            }
            if layer == 0 {
                blocks = ids;
            }
        }
        Ok((y, Self { blocks }))
    }
}

/// A palette with the indices of 16x16x16 blocks or biomes
fn read_storage(data: &mut Bytes, biomes: bool) -> Result<Box<[u32]>> {
    let header = data.try_get_u8()?;
    ensure!(header & 1 == 1, "the palette is NBT, which is only for files");
    let bits = usize::from(header >> 1);
    if biomes && bits == 127 {
        return Ok(Box::default()); // The same as in the section below
    }
    ensure!(matches!(bits, 0..=6 | 8 | 16), "{bits} bits per block");
    let mut words = Vec::new();
    if bits > 0 {
        let count = BLOCKS.div_ceil(32 / bits);
        ensure!(data.remaining() >= count * 4, "too short for the indices");
        words.extend((0..count).map(|_| data.get_u32_le()));
    }
    let size = if bits == 0 { 1 } else { data.read_var_int()? };
    ensure!((1..=BLOCKS as i32).contains(&size), "{size} entries in the palette");
    let entries = (0..size).map(|_| Ok(data.read_var_int()? as u32)).collect::<Result<Vec<_>>>()?;
    if bits == 0 {
        return Ok(vec![entries[0]; BLOCKS].into());
    }
    let per_word = 32 / bits;
    (0..BLOCKS)
        .map(|index| {
            let entry = words[index / per_word] >> (index % per_word * bits) & ((1 << bits) - 1);
            entries.get(entry as usize).copied().with_context(|| format!("entry {entry} of {size} in the palette"))
        })
        .collect()
}

pub fn read_nbt(raw: &[u8]) -> Result<nbtx::NbtMap> {
    let mut reader = std::io::Cursor::new(raw);
    let value: HashMap<String, nbtx::Value> = nbtx::from_net_bytes(&mut reader)?;
    ensure!(reader.position() == raw.len() as u64, "{} bytes too many", raw.len() as u64 - reader.position());
    Ok(nbtx::NbtMap::from_map(value))
}

/// The names of all blocks of the newest version, by runtime id
pub fn palette() -> &'static [String] {
    static PALETTE: OnceLock<Vec<String>> = OnceLock::new();
    PALETTE.get_or_init(|| read_palette().expect("the block palette of this repository can be read"))
}

fn read_palette() -> Result<Vec<String>> {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/bedrock/block_palette.26_40.nbt");
    let mut data = Vec::new();
    GzDecoder::new(std::fs::File::open(file)?).read_to_end(&mut data)?;
    let (palette, _): (valence_nbt::Compound, String) = valence_nbt::from_binary(&mut data.as_slice())?;
    let Some(valence_nbt::Value::List(valence_nbt::List::Compound(blocks))) = palette.get("blocks") else {
        bail!("there are no blocks in {file}");
    };
    blocks
        .iter()
        .map(|block| match block.get("name") {
            Some(valence_nbt::Value::String(name)) => Ok(name.clone()),
            _ => bail!("a block has no name"),
        })
        .collect()
}

pub fn block_name(runtime_id: u32) -> &'static str {
    palette().get(runtime_id as usize).map_or("an unknown block", String::as_str)
}

fn air() -> u32 {
    static AIR: OnceLock<u32> = OnceLock::new();
    *AIR.get_or_init(|| palette().iter().position(|name| name == "minecraft:air").expect("there is air") as u32)
}
