//! The blocks of each Bedrock version, and which of them belongs to a Java block
//!
//! Ported from: org/geysermc/geyser/registry/type/BlockMappings.java
//! Ported from: org/geysermc/geyser/registry/type/GeyserBedrockBlock.java
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/type
//!
//! What belongs to the games is read from `tables/blocks.bin`, which `populator::block_table` makes.
//! Only what custom blocks change is kept in memory.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::iter;
use std::sync::Arc;

use bytes::Bytes;
use geyserite_protocol_java::packets::clientbound::Direction;

use super::types::{BedrockBlockState, BedrockBlockStateValue};
use crate::level::block::{BlockState, JavaBlock};
use crate::tables::{Numbers, Parts};

static TABLE: Parts = Parts::new(include_bytes!("../../tables/blocks.bin"));

/// The parts of the table. The ones for each version are lists in the order of `VERSIONS`.
pub(super) mod part {
    /// The different identifiers
    pub const IDENTIFIERS: usize = 0;
    /// The different states, see `BedrockBlockStates`
    pub const STATES: usize = 1;
    /// For each different block of all versions, which identifier and which states it has
    pub const BLOCKS: usize = 2;
    /// The palette of each version as numbers of the different blocks, the index is the runtime ID
    pub const PALETTES: usize = 3;
    /// The runtime ID of every Java block state, for each version
    pub const JAVA_BLOCKS: usize = 4;
    /// The data driven blocks of each version, their names and their network NBT in turns
    pub const DATA_DRIVEN_BLOCKS: usize = 5;
    /// The name of the palette of each version
    pub const VERSIONS: usize = 6;
}

/// The properties of a Bedrock block state with their values, sorted by name
///
/// They stay as they are in the table: the name of a property, the kind of its value, and then the
/// value. The length of text is in front of it.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct BedrockBlockStates(&'static [u8]);

const BYTE: u8 = 0;
const INT: u8 = 1;
const TEXT: u8 = 2;

impl BedrockBlockStates {
    /// What [`Self::new`] reads
    pub fn write<'a>(
        states: impl IntoIterator<Item = (&'a String, &'a BedrockBlockStateValue)>,
    ) -> Vec<u8> {
        let mut bytes = Vec::new();
        let write_text = |bytes: &mut Vec<u8>, text: &str| {
            let length = u16::try_from(text.len()).expect("text of NBT is not longer");
            bytes.extend(length.to_le_bytes());
            bytes.extend(text.as_bytes());
        };
        for (name, value) in states {
            write_text(&mut bytes, name);
            match value {
                BedrockBlockStateValue::Byte(value) => bytes.extend([BYTE, *value as u8]),
                BedrockBlockStateValue::Int(value) => {
                    bytes.push(INT);
                    bytes.extend(value.to_le_bytes());
                }
                BedrockBlockStateValue::String(value) => {
                    bytes.push(TEXT);
                    write_text(&mut bytes, value);
                }
            }
        }
        bytes
    }

    pub const fn new(bytes: &'static [u8]) -> Self {
        Self(bytes)
    }

    /// See [`Self::write`]. Blocks have the same states if these are the same.
    pub fn bytes(self) -> &'static [u8] {
        self.0
    }

    pub fn iter(self) -> impl Iterator<Item = (&'static str, BedrockBlockStateValue)> {
        fn take<const LENGTH: usize>(rest: &mut &'static [u8]) -> [u8; LENGTH] {
            let (taken, left) = rest.split_first_chunk().expect("states are complete");
            *rest = left;
            *taken
        }
        let take_text = |rest: &mut &'static [u8]| {
            let length = u16::from_le_bytes(take(rest));
            let (text, left) = rest.split_at(length.into());
            *rest = left;
            std::str::from_utf8(text).expect("names and values are text")
        };
        let mut rest = self.0;
        iter::from_fn(move || {
            if rest.is_empty() {
                return None;
            }
            let name = take_text(&mut rest);
            let [kind] = take(&mut rest);
            let value = match kind {
                BYTE => BedrockBlockStateValue::Byte(i8::from_le_bytes(take(&mut rest))),
                INT => BedrockBlockStateValue::Int(i32::from_le_bytes(take(&mut rest))),
                _ => BedrockBlockStateValue::String(take_text(&mut rest).to_string()),
            };
            Some((name, value))
        })
    }
}

impl fmt::Debug for BedrockBlockStates {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_map().entries(self.iter()).finish()
    }
}

/// A block state in the palette of a Bedrock version
#[derive(Debug, Clone, Copy)]
pub struct BedrockBlock {
    pub runtime_id: i32,
    pub identifier: &'static str,
    pub states: BedrockBlockStates,
}

impl BedrockBlock {
    pub fn state(&self, name: &str) -> Option<BedrockBlockStateValue> {
        self.states.iter().find(|(it, _)| *it == name).map(|(_, value)| value)
    }

    /// The properties as `name=value`, sorted by name and separated by a comma
    pub fn properties(&self) -> String {
        let properties = self.states.iter().map(|(name, value)| match value {
            BedrockBlockStateValue::Byte(value) => format!("{name}={value}"),
            BedrockBlockStateValue::Int(value) => format!("{name}={value}"),
            BedrockBlockStateValue::String(value) => format!("{name}={value}"),
        });
        properties.collect::<Vec<_>>().join(",")
    }
}

impl Default for BedrockBlock {
    fn default() -> Self {
        Self { runtime_id: 0, identifier: "minecraft:air", states: BedrockBlockStates::default() }
    }
}

/// The states of all custom blocks, in the order that they have in every palette
#[derive(Debug, Default)]
pub struct CustomBlockStates {
    /// The runtime IDs are different in each version, here they are 0
    states: Vec<BedrockBlock>,
    /// By identifier and properties
    by_name: HashMap<(&'static str, &'static str), usize>,
}

impl CustomBlockStates {
    /// They are kept until the process ends, like the ones of Bedrock itself
    pub fn new(states: impl IntoIterator<Item = BedrockBlockState>) -> Result<&'static Self, String> {
        let mut kept = HashSet::new();
        let states = states.into_iter().map(|state| BedrockBlock {
            runtime_id: 0,
            identifier: keep_text(&mut kept, state.identifier),
            states: BedrockBlockStates::new(keep(&mut kept, BedrockBlockStates::write(&state.states))),
        });
        let mut states: Vec<_> = states.collect();
        states.sort_by_cached_key(|state| hash(state.identifier));

        let mut by_name = HashMap::new();
        for (index, state) in states.iter().enumerate() {
            let properties = keep_text(&mut kept, state.properties());
            if by_name.insert((state.identifier, properties), index).is_some() {
                return Err(format!("There are two custom blocks like {state:?}"));
            }
        }
        Ok(Box::leak(Box::new(Self { states, by_name })))
    }

    /// Which of them has these properties, written as `name=value`, sorted by name and separated by
    /// a comma
    pub fn find(&self, identifier: &str, properties: &str) -> Option<usize> {
        self.by_name.get(&(identifier, properties)).copied()
    }
}

/// Keeps bytes until the process ends, equal ones only once. All states of a block have the same
/// identifier, and all heads have the same properties.
fn keep(kept: &mut HashSet<&'static [u8]>, bytes: Vec<u8>) -> &'static [u8] {
    if let Some(same) = kept.get(&*bytes) {
        return same;
    }
    let bytes = Box::leak(bytes.into_boxed_slice());
    kept.insert(bytes);
    bytes
}

fn keep_text(kept: &mut HashSet<&'static [u8]>, text: String) -> &'static str {
    std::str::from_utf8(keep(kept, text.into_bytes())).expect("it was text before")
}

/// The place of a custom block state in the palette of a version
#[derive(Debug, Clone, Copy)]
struct Place {
    runtime_id: i32,
    /// How many blocks of the version itself are in front of it
    vanilla_before: i32,
}

/// The identifier of a custom block and what the client needs to know about it as network NBT
pub type CustomBlockDefinition = (Box<str>, Bytes);

/// How a Bedrock version shows the blocks of Java
#[derive(Debug, Clone)]
pub struct BlockMappings {
    /// The blocks of the version itself, as numbers of the different blocks
    palette: Numbers<2>,
    /// For every Java block state of vanilla its place in `palette`
    java_to_bedrock: Numbers<2>,
    /// The Java block states that are shown as a custom block, sorted, with its runtime ID
    overrides: Vec<(i32, i32)>,
    custom: &'static CustomBlockStates,
    /// Where the custom ones are in the palette
    places: Vec<Place>,
    data_driven_blocks: Parts,
    custom_blocks: Arc<[CustomBlockDefinition]>,
    pub bedrock_air: BedrockBlock,
    pub bedrock_water_id: i32,
    /// What a block is while a piston moves it
    pub bedrock_moving_block: BedrockBlock,
}

impl BlockMappings {
    /// `palette` is its name in `PALETTES`. The overrides say which custom state is shown for a Java
    /// block state.
    pub fn new(
        palette: &str,
        custom: &'static CustomBlockStates,
        overrides: impl IntoIterator<Item = (i32, usize)>,
        custom_blocks: Arc<[CustomBlockDefinition]>,
    ) -> Result<Self, String> {
        let version = TABLE.parts(part::VERSIONS).iter().position(|name| name == palette.as_bytes());
        let version = version.ok_or("tables/blocks.bin doesn't have this version")?;
        let java_to_bedrock = TABLE.parts(part::JAVA_BLOCKS).numbers(version);
        let (states_in_table, java_states) = (java_to_bedrock.len(), JavaBlock::vanilla_states());
        if states_in_table != java_states {
            return Err(format!("tables/blocks.bin has {states_in_table} Java block states instead of {java_states}"));
        }
        let mut mappings = Self {
            palette: TABLE.parts(part::PALETTES).numbers(version),
            java_to_bedrock,
            overrides: Vec::new(),
            custom,
            places: Vec::with_capacity(custom.states.len()),
            data_driven_blocks: TABLE.parts(part::DATA_DRIVEN_BLOCKS).parts(version),
            custom_blocks,
            bedrock_air: BedrockBlock::default(),
            bedrock_water_id: 0,
            bedrock_moving_block: BedrockBlock::default(),
        };
        let (mut identifier, mut vanilla) = ("", 0..0);
        for (state, index) in custom.states.iter().zip(0..) {
            // The states of a block follow each other
            if state.identifier != identifier {
                (identifier, vanilla) = (state.identifier, mappings.vanilla_named(state.identifier));
            }
            // The client sorts its blocks by the hash of their name
            let vanilla_before = vanilla.end as i32;
            if vanilla.clone().any(|block| states(mappings.palette.at(block)) == state.states) {
                return Err(format!("Bedrock already has the custom block {state:?}"));
            }
            mappings.places.push(Place { runtime_id: vanilla_before + index, vanilla_before });
        }
        mappings.overrides =
            overrides.into_iter().map(|(java_id, state)| (java_id, mappings.places[state].runtime_id)).collect();
        mappings.overrides.sort_unstable();

        let block_of = |java_state: &str| {
            BlockState::by_identifier(java_state)
                .map(|state| mappings.get_bedrock_block(state.java_id()))
                .ok_or_else(|| format!("Java has no {java_state}"))
        };
        let (air, water) = (block_of("minecraft:air")?, block_of("minecraft:water[level=0]")?);
        let moving_block = block_of("minecraft:moving_piston[facing=north,type=normal]")?;
        mappings.bedrock_air = air;
        mappings.bedrock_water_id = water.runtime_id;
        mappings.bedrock_moving_block = moving_block;
        Ok(mappings)
    }

    /// How many blocks the palette has
    pub fn len(&self) -> usize {
        self.palette.len() + self.places.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The whole palette in the order of the runtime IDs
    pub fn blocks(&self) -> impl Iterator<Item = BedrockBlock> + '_ {
        (0..self.len() as i32).filter_map(|runtime_id| self.block(runtime_id))
    }

    pub fn block(&self, runtime_id: i32) -> Option<BedrockBlock> {
        let index = self.places.partition_point(|place| place.runtime_id < runtime_id);
        if self.places.get(index).is_some_and(|place| place.runtime_id == runtime_id) {
            return Some(BedrockBlock { runtime_id, ..self.custom.states[index] });
        }
        let vanilla = usize::try_from(runtime_id).ok()?.checked_sub(index)?;
        let block = self.palette.get(vanilla)?;
        Some(BedrockBlock { runtime_id, identifier: identifier(block), states: states(block) })
    }

    /// The runtime ID of a block that has this one in the palette without custom blocks
    pub fn runtime_id_of(&self, vanilla: usize) -> i32 {
        let vanilla = vanilla as i32;
        vanilla + self.places.partition_point(|place| place.vanilla_before <= vanilla) as i32
    }

    /// The runtime ID of a custom block. The properties are written as `name=value`, sorted by
    /// name and separated by a comma.
    ///
    /// Ported from: `BlockMappings.customBlockStateDefinitions`
    pub fn custom_state_id(&self, identifier: &str, properties: &str) -> Option<u32> {
        let index = self.custom.find(identifier, properties)?;
        Some(self.places[index].runtime_id as u32)
    }

    /// The blocks that the client gets from us at the start of the game, with their network NBT.
    /// Those of Bedrock itself come first, then the custom ones.
    pub fn block_properties(&self) -> impl Iterator<Item = (&str, Bytes)> {
        let own = self.data_driven_blocks;
        let own = (0..own.len() / 2).map(move |block| (own.text(2 * block), Bytes::from_static(own.at(2 * block + 1))));
        own.chain(self.custom_blocks.iter().map(|(identifier, nbt)| (&**identifier, nbt.clone())))
    }

    pub fn custom_block_count(&self) -> usize {
        self.custom_blocks.len()
    }

    /// If a custom block is shown for this block state of vanilla
    ///
    /// Ported from: `BlockRegistries.CUSTOM_BLOCK_STATE_OVERRIDES.get(javaId) != null`
    pub fn is_replaced(&self, java_id: i32) -> bool {
        self.vanilla_id(java_id).is_some() && self.override_of(java_id).is_some()
    }

    fn override_of(&self, java_id: i32) -> Option<i32> {
        let index = self.overrides.binary_search_by_key(&java_id, |(java_id, _)| *java_id).ok()?;
        Some(self.overrides[index].1)
    }

    /// The runtime ID of a Java block state
    pub fn get_bedrock_block_id(&self, java_id: i32) -> i32 {
        self.override_of(java_id).or_else(|| self.vanilla_id(java_id)).unwrap_or(self.bedrock_air.runtime_id)
    }

    pub fn get_bedrock_block(&self, java_id: i32) -> BedrockBlock {
        self.block(self.get_bedrock_block_id(java_id)).unwrap_or(self.bedrock_air)
    }

    /// The runtime ID of a Java block state if no custom block replaced it
    ///
    /// Ported from: `BlockMappings.getVanillaBedrockBlock`
    pub fn get_vanilla_bedrock_block_id(&self, java_id: i32) -> i32 {
        self.vanilla_id(java_id).unwrap_or_else(|| self.get_bedrock_block_id(java_id))
    }

    pub fn get_vanilla_bedrock_block(&self, java_id: i32) -> BedrockBlock {
        self.block(self.get_vanilla_bedrock_block_id(java_id)).unwrap_or(self.bedrock_air)
    }

    /// `None` for what isn't a Java block state of vanilla
    fn vanilla_id(&self, java_id: i32) -> Option<i32> {
        let vanilla = self.java_to_bedrock.get(usize::try_from(java_id).ok()?)?;
        Some(self.runtime_id_of(vanilla))
    }

    /// The empty item frame that looks into a direction, as Java numbers them. It holds neither a
    /// map nor a photo.
    ///
    /// Ported from: `BlockMappings.getItemFrame` and `ItemFrameEntity.buildBlockDefinition`
    pub fn item_frame(&self, glow: bool, facing: Direction) -> Option<u32> {
        let frame = [
            ("facing_direction".to_string(), BedrockBlockStateValue::Int(facing as i32)),
            ("item_frame_map_bit".to_string(), BedrockBlockStateValue::Byte(0)),
            ("item_frame_photo_bit".to_string(), BedrockBlockStateValue::Byte(0)),
        ];
        let frame = BedrockBlockStates::write(frame.iter().map(|(name, value)| (name, value)));
        let mut frames = self.vanilla_named(if glow { "minecraft:glow_frame" } else { "minecraft:frame" });
        let block = frames.find(|block| states(self.palette.at(*block)).bytes() == frame)?;
        Some(self.runtime_id_of(block) as u32)
    }

    /// The places in `palette` of all blocks of the version itself with this identifier
    fn vanilla_named(&self, name: &str) -> std::ops::Range<usize> {
        let (wanted, hash_of) = (hash(name), |block| hash(identifier(block)));
        let first = self.palette.partition_point(|block| hash_of(block) < wanted);
        let end = self.palette.partition_point(|block| hash_of(block) <= wanted);
        first..end
    }
}

/// Without any blocks, so every Java block state has the runtime ID 0
#[cfg(test)]
impl Default for BlockMappings {
    fn default() -> Self {
        Self {
            palette: Numbers::default(),
            java_to_bedrock: Numbers::default(),
            overrides: Vec::new(),
            custom: CustomBlockStates::new([]).unwrap(),
            places: Vec::new(),
            data_driven_blocks: Parts::new(&[0; 4]),
            custom_blocks: Arc::default(),
            bedrock_air: BedrockBlock::default(),
            bedrock_water_id: 0,
            bedrock_moving_block: BedrockBlock::default(),
        }
    }
}

#[cfg(test)]
impl BlockMappings {
    /// Shows these Java block states as the blocks with these runtime IDs, like custom blocks do
    pub(crate) fn with_overrides(mut self, overrides: impl IntoIterator<Item = (i32, i32)>) -> Self {
        self.overrides = overrides.into_iter().collect();
        self.overrides.sort_unstable();
        self
    }
}

fn identifier(block: usize) -> &'static str {
    TABLE.parts(part::IDENTIFIERS).text(TABLE.numbers::<2>(part::BLOCKS).at(2 * block))
}

fn states(block: usize) -> BedrockBlockStates {
    let states = TABLE.numbers::<2>(part::BLOCKS).at(2 * block + 1);
    BedrockBlockStates::new(TABLE.parts(part::STATES).at(states))
}

/// The hash by which Bedrock sorts its blocks, FNV-1. Unlike FNV-1a, it multiplies first.
pub(super) fn hash(identifier: &str) -> u64 {
    identifier.bytes().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        hash.wrapping_mul(0x0000_0100_0000_01b3) ^ u64::from(byte)
    })
}
