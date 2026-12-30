//! Reads chunks the way the client does. A real client crashes or shows a hole where this fails.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{bail, ensure, Context, Result};
use bedrock_protocol_rs::packet::{BlockPropertyData, LevelChunkPacket};
use bedrock_protocol_rs::types::nbt::read_network_nbt_compound_raw;
use bedrock_protocol_rs::types::VarIntRead;
use bytes::{Buf, Bytes};
use flate2::read::GzDecoder;

use super::Version;

const BLOCKS: usize = 16 * 16 * 16;

/// Which part of the world a chunk of a dimension covers, in sections
#[derive(Debug, Clone, Copy)]
pub struct Height {
    pub lowest: i32,
    pub count: usize,
}

/// The blocks, and the water that is in them
pub struct Section {
    layers: [Box<[u32]>; 2],
}

/// Everything a chunk says, as it was sent
pub struct Contents {
    /// The layers of each section by its height. The second one has the water.
    pub sections: BTreeMap<i32, Vec<Box<[u32]>>>,
    /// Of every section of the dimension. An empty one is the same as the one below.
    pub biomes: Vec<Box<[u32]>>,
    pub block_entities: Vec<nbtx::NbtMap>,
}

pub struct Chunk {
    sections: HashMap<i32, Section>,
    /// Where they are and what they say, in network NBT
    pub block_entities: Vec<nbtx::NbtMap>,
}

impl Height {
    pub const OVERWORLD: Self = Self { lowest: -4, count: 24 };

    /// The server can say that the overworld is another one.
    pub fn of(dimension: i32, overworld: Self) -> Self {
        match dimension {
            0 => overworld,
            1 => Self { lowest: 0, count: 8 },
            _ => Self { lowest: 0, count: 16 },
        }
    }

    /// Whether a block at this height is in the dimension
    pub fn has(&self, y: i32) -> bool {
        (self.lowest..self.lowest + self.count as i32).contains(&(y >> 4))
    }
}

impl Contents {
    pub fn read(packet: &LevelChunkPacket, height: Height, palette: &Palette) -> Result<Self> {
        ensure!(!packet.request_sub_chunks && !packet.cache_enabled, "the client does not ask for sections here");
        let mut data = Bytes::from(packet.data.clone());
        ensure!(
            packet.sub_chunk_count as usize <= height.count,
            "{} sections, but the dimension only has {}",
            packet.sub_chunk_count,
            height.count
        );
        let mut sections = BTreeMap::new();
        for index in 0..packet.sub_chunk_count as i32 {
            let (y, layers) = read_layers(&mut data, palette).with_context(|| format!("section {index}"))?;
            ensure!(y == height.lowest + index, "section {index} says it is at {y}");
            sections.insert(y, layers);
        }
        let mut biomes = Vec::with_capacity(height.count);
        for index in 0..height.count {
            biomes.push(read_storage(&mut data, true).with_context(|| format!("biomes of section {index}"))?);
        }
        let border_blocks = data.try_get_u8().context("the border blocks")?;
        ensure!(border_blocks == 0, "{border_blocks} border blocks, which only Education Edition has");
        let mut block_entities = Vec::new();
        while data.has_remaining() {
            let index = block_entities.len();
            let raw = read_network_nbt_compound_raw(&mut data).with_context(|| format!("block entity {index}"))?;
            block_entities.push(read_nbt(&raw).with_context(|| format!("block entity {index}"))?);
        }
        Ok(Self { sections, biomes, block_entities })
    }
}

impl Chunk {
    pub fn read(packet: &LevelChunkPacket, height: Height, palette: &Palette) -> Result<Self> {
        let contents = Contents::read(packet, height, palette)?;
        let section = |layers: Vec<Box<[u32]>>| {
            let mut layers = layers.into_iter();
            Section { layers: [(); 2].map(|()| layers.next().unwrap_or_else(|| palette.nothing())) }
        };
        let sections = contents.sections.into_iter().map(|(y, layers)| (y, section(layers))).collect();
        Ok(Self { sections, block_entities: contents.block_entities })
    }

    pub fn forget_blocks(&mut self) {
        self.sections = HashMap::new();
        self.block_entities = Vec::new();
    }

    /// The runtime ids of a block and of the water in it, or nothing where the server sent no section
    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<[u32; 2]> {
        let section = self.sections.get(&(y >> 4))?;
        Some(section.layers.each_ref().map(|layer| layer[index(x, y, z)]))
    }

    pub fn set_block(&mut self, (x, y, z): (i32, i32, i32), layer: usize, block: u32, palette: &Palette) {
        let section = self.sections.entry(y >> 4);
        let section = section.or_insert_with(|| Section { layers: [palette.nothing(), palette.nothing()] });
        section.layers[layer][index(x, y, z)] = block;
    }
}

fn index(x: i32, y: i32, z: i32) -> usize {
    ((x & 15) << 8 | (z & 15) << 4 | (y & 15)) as usize
}

/// The height of a section and its layers
fn read_layers(data: &mut Bytes, palette: &Palette) -> Result<(i32, Vec<Box<[u32]>>)> {
    let version = data.try_get_u8()?;
    ensure!(version == 9, "version {version}");
    let count = data.try_get_u8()?;
    let y = i32::from(data.try_get_i8()?);
    let mut layers = Vec::with_capacity(count.into());
    for layer in 0..count {
        let ids = read_storage(data, false).with_context(|| format!("layer {layer}"))?;
        if let Some(unknown) = ids.iter().find(|id| **id as usize >= palette.names.len()) {
            bail!("layer {layer} has the block {unknown}, but there are only {}", palette.names.len());
        }
        layers.push(ids);
    }
    Ok((y, layers))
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
    if let Some(blocks_per_word) = 32usize.checked_div(bits) {
        let count = BLOCKS.div_ceil(blocks_per_word);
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

/// The names of all blocks a server knows, by runtime id
#[derive(Clone)]
pub struct Palette {
    names: Vec<Arc<str>>,
    /// The properties of each of them, for messages
    states: Vec<Arc<str>>,
    air: u32,
}

impl Palette {
    /// Those of the game itself
    pub fn vanilla(version: Version) -> Self {
        static KNOWN: Mutex<BTreeMap<&str, Palette>> = Mutex::new(BTreeMap::new());
        let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        let read = || read_palette(version.palette).expect("the palettes of this repository can be read");
        known.entry(version.palette).or_insert_with(read).clone()
    }

    /// Adds the blocks a server has of its own. The client then numbers all of them by the hashes of
    /// their names, which has to come out as the numbers of the server.
    pub fn with(mut self, custom: &[BlockPropertyData]) -> Result<Self> {
        let known: HashSet<Arc<str>> = self.names.iter().cloned().collect();
        // Since 26.50 the server describes some blocks of the game as well
        for block in custom.iter().filter(|block| !known.contains(&*block.name)) {
            let states = states_of(&read_nbt(&block.nbt)?).with_context(|| format!("the block {}", block.name))?;
            self.names.extend(std::iter::repeat_n(Arc::from(&*block.name), states.len()));
            self.states.extend(states);
        }
        Self::numbered(self.names.into_iter().zip(self.states).collect())
    }

    fn numbered(mut blocks: Vec<(Arc<str>, Arc<str>)>) -> Result<Self> {
        blocks.sort_by_cached_key(|(name, _)| hash(name));
        let (names, states): (Vec<_>, Vec<_>) = blocks.into_iter().unzip();
        let air = names.iter().position(|name| &**name == "minecraft:air").context("there is no air")? as u32;
        Ok(Self { names, states, air })
    }

    /// The name of a block with its properties
    pub fn describe(&self, runtime_id: u32) -> String {
        let state = self.states.get(runtime_id as usize).map_or("", |state| state);
        format!("{}[{state}]", self.name(runtime_id))
    }

    /// The runtime id of every block by its name with its properties
    pub fn ids(&self) -> HashMap<String, u32> {
        (0..self.names.len() as u32).map(|id| (self.describe(id), id)).collect()
    }

    fn nothing(&self) -> Box<[u32]> {
        vec![self.air; BLOCKS].into()
    }

    pub fn name(&self, runtime_id: u32) -> &str {
        self.names.get(runtime_id as usize).map_or("an unknown block", |name| name)
    }
}

/// All combinations of values the properties of a block have. The first property changes the fastest.
fn states_of(block: &nbtx::NbtMap) -> Result<Vec<Arc<str>>> {
    use nbtx::Value;
    let Some(Value::List(properties)) = block.get("properties") else {
        return Ok(vec!["".into()]);
    };
    let mut states: Vec<BTreeMap<&str, String>> = vec![BTreeMap::new()];
    for property in properties {
        let Value::Compound(property) = property else { bail!("a property that is not a compound") };
        let (Some(Value::String(name)), Some(Value::List(values))) = (property.get("name"), property.get("enum"))
        else {
            bail!("a property without a name or values")
        };
        let with = |value: &Value| {
            let value = match value {
                Value::String(value) => value.clone(),
                Value::Byte(value) => value.to_string(),
                Value::Int(value) => value.to_string(),
                other => format!("{other:?}"),
            };
            states
                .iter()
                .map(|state| {
                    state.iter().map(|(name, value)| (*name, value.clone())).chain([(&**name, value.clone())]).collect()
                })
                .collect::<Vec<_>>()
        };
        states = values.iter().flat_map(with).collect();
    }
    let describe =
        |state: BTreeMap<&str, String>| state.iter().map(|(name, value)| format!("{name}={value}")).collect::<Vec<_>>();
    Ok(states.into_iter().map(|state| describe(state).join(",").into()).collect())
}

/// FNV-1 with 64 bits
fn hash(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| hash.wrapping_mul(0x100_0000_01b3) ^ u64::from(byte))
}

fn read_palette(version: &str) -> Result<Palette> {
    let blocks = read_blocks(version)?;
    let blocks = blocks.iter().map(|block| Ok((Arc::from(block_name(block)?), Arc::from(states(block)))));
    Palette::numbered(blocks.collect::<Result<_>>()?)
}

fn states(block: &valence_nbt::Compound) -> String {
    match block.get("states") {
        Some(valence_nbt::Value::Compound(states)) => describe_states(states),
        _ => String::new(),
    }
}

/// The properties of a block in the order of the alphabet
pub fn describe_states(states: &valence_nbt::Compound) -> String {
    use valence_nbt::Value;
    let mut states: Vec<_> = states
        .iter()
        .map(|(name, value)| match value {
            Value::String(value) => format!("{name}={value}"),
            Value::Byte(value) => format!("{name}={value}"),
            Value::Int(value) => format!("{name}={value}"),
            other => format!("{name}={other:?}"),
        })
        .collect();
    states.sort_unstable();
    states.join(",")
}

fn block_name(block: &valence_nbt::Compound) -> Result<&str> {
    match block.get("name") {
        Some(valence_nbt::Value::String(name)) => Ok(name),
        _ => bail!("a block has no name"),
    }
}

fn read_blocks(version: &str) -> Result<Vec<valence_nbt::Compound>> {
    read_list(&format!("bedrock/block_palette.{version}.nbt"), "blocks")
}

/// A list of compounds in one of the files the proxy is built with
pub fn read_list(resource: &str, name: &str) -> Result<Vec<valence_nbt::Compound>> {
    let file = format!("{}/../../resources/{resource}", env!("CARGO_MANIFEST_DIR"));
    let mut data = Vec::new();
    GzDecoder::new(std::fs::File::open(&file)?).read_to_end(&mut data)?;
    let (mut root, _): (valence_nbt::Compound, String) = valence_nbt::from_binary(&mut data.as_slice())?;
    match root.remove(name) {
        Some(valence_nbt::Value::List(valence_nbt::List::Compound(list))) => Ok(list),
        _ => bail!("there are no {name} in {file}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_blocks_shift_the_others() {
        let vanilla = Palette::vanilla(Version::default());
        let count = vanilla.names.len();
        let sorted = vanilla.names.windows(2).all(|pair| hash(&pair[0]) <= hash(&pair[1]));
        assert!(sorted);
        // An empty compound in network NBT
        let block = BlockPropertyData { name: "geyser:test".to_owned(), nbt: vec![10, 0, 0].into() };
        let grass = BlockPropertyData { name: "minecraft:grass_block".to_owned(), ..block.clone() };
        let palette = vanilla.with(&[block, grass]).unwrap();
        assert_eq!(palette.names.len(), count + 1);
        let id = palette.names.iter().position(|name| &**name == "geyser:test").unwrap() as u32;
        assert_eq!(palette.name(id), "geyser:test");
        assert_eq!(palette.name(palette.air), "minecraft:air");
    }
}
