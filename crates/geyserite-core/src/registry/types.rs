//! Common types used by registries
//!
//! Ported from: org/geysermc/geyser/registry/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/type

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use geyserite_protocol_java::packets::clientbound::Direction;

/// The value of a property in Bedrock's block palette
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BedrockBlockStateValue {
    Byte(i8),
    Int(i32),
    String(String),
}

/// A block state as Bedrock's block palette has it, while it is remapped
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BedrockBlockState {
    pub identifier: String,
    pub states: BTreeMap<String, BedrockBlockStateValue>,
}

/// Item mapping between Java and Bedrock
///
/// Ported from: org/geysermc/geyser/registry/type/ItemMapping.java
#[derive(Debug, Clone)]
pub struct ItemMapping {
    /// Java item ID
    pub java_id: i32,
    /// Bedrock runtime ID
    pub bedrock_runtime_id: i32,
    /// Bedrock item ID (string)
    pub bedrock_identifier: String,
    /// Java item identifier
    pub java_identifier: String,
    /// Whether the client doesn't have this item and gets another one, with the name of this item
    ///
    /// Ported from: `ItemMapping.hasTranslation`
    pub java_only: bool,
    /// Whether this is a block item
    pub is_block: bool,
    /// Whether this mapping represents a Bedrock entity placer (principally spawn eggs).
    ///
    /// Sourced from `items.json`'s `is_entity_placer` flag and consumed while creating
    /// palette-local custom-item v2 component NBT, matching Java's
    /// `GeyserMappingItem.isEntityPlacer()` fallback.
    pub is_entity_placer: bool,
    /// The Bedrock block that belongs to this item, `None` if Bedrock wants none
    ///
    /// Ported from: `ItemMapping.getBedrockBlockDefinition()`
    pub bedrock_block_runtime_id: Option<i32>,
    /// Default block state ID for block items (Java block state)
    pub default_block_state_id: i32,
    /// Bedrock item data/damage value (pre-flattening aux value).
    ///
    /// Matches Java's `ItemMapping.getBedrockData()` - sourced from the `bedrock_data` field
    /// in `items.json` (`JavaItemEntry::bedrock_data`). Used e.g. to distinguish which of
    /// several legacy block-item variants a single Bedrock identifier represents. Almost
    /// always `0` for modern (post-flattening) items.
    pub bedrock_data: i32,
}

/// Sound mapping between Java and Bedrock
///
/// Based on Java's SoundMapping record
#[derive(Debug, Clone)]
pub struct SoundMapping {
    /// Java sound identifier
    pub java: String,
    /// Bedrock sound identifier (None if same as Java)
    pub bedrock: Option<String>,
    /// Playsound identifier for Bedrock
    pub playsound: Option<String>,
    /// Extra data needed for Bedrock
    pub extra_data: i32,
    /// Entity identifier (default ":")
    pub identifier: String,
    /// Whether this is a level event
    pub level_event: bool,
    /// Pitch adjustment factor
    pub pitch_adjust: f32,
}

impl SoundMapping {
    /// Create a new sound mapping
    pub fn new(
        java: impl Into<String>,
        bedrock: Option<String>,
        playsound: Option<String>,
        extra_data: i32,
        identifier: Option<String>,
        level_event: bool,
        pitch_adjust: f32,
    ) -> Self {
        Self {
            java: java.into(),
            bedrock: bedrock.filter(|s| !s.is_empty()),
            playsound: playsound.filter(|s| !s.is_empty()),
            extra_data,
            identifier: identifier.filter(|s| !s.is_empty()).unwrap_or_else(|| ":".to_string()),
            level_event,
            pitch_adjust,
        }
    }
}

/// A Bedrock event selected by `particles.json`.
///
/// Either a `ParticleType` or a `LevelEvent` of Cloudburst. Particle IDs are
/// protocol-versioned, so retaining the semantic value here is necessary to
/// encode the right raw level-event ID for every session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleEventType {
    Particle(bedrock_protocol_rs::types::ParticleType),
    LevelEvent(bedrock_protocol_rs::types::LevelEvent),
}

impl ParticleEventType {
    /// Resolves the semantic event to the packet ID for this Bedrock protocol.
    pub fn id_for_protocol(self, protocol_version: i32) -> Option<i32> {
        match self {
            Self::Particle(particle_type) => particle_type.id(protocol_version).map(|id| {
                // Cloudburst's `LEVEL_EVENT_PARTICLE_TYPE` offset. The
                // protocol crate applies the same value in
                // `LevelEventPacket::particle_type`.
                0x4000 + id
            }),
            Self::LevelEvent(level_event) => Some(level_event.id()),
        }
    }
}

/// Biome mapping between Java and Bedrock
///
/// Based on biome identifier mappings
#[derive(Debug, Clone)]
pub struct BiomeMapping {
    /// Java biome identifier
    pub java_identifier: String,
    /// Bedrock biome ID
    pub bedrock_id: i32,
}

/// Item mappings for a specific protocol version
///
/// Based on Java's ItemMappings
#[derive(Debug, Clone, Default)]
pub struct ItemMappings {
    /// Java ID to mapping
    pub items: HashMap<i32, ItemMapping>,
    /// Identifier to Java ID
    pub identifier_to_java: HashMap<String, i32>,
}

impl ItemMappings {
    /// Create new empty item mappings
    pub fn new() -> Self {
        Self::default()
    }

    /// Get item mapping by Java ID
    pub fn get_by_java_id(&self, id: i32) -> Option<&ItemMapping> {
        self.items.get(&id)
    }

    /// Get item mapping by identifier
    pub fn get_by_identifier(&self, identifier: &str) -> Option<&ItemMapping> {
        self.identifier_to_java
            .get(identifier)
            .and_then(|id| self.items.get(id))
    }
}

/// The properties of a Bedrock block state with their values, sorted by name
pub type BedrockBlockStates = [(String, BedrockBlockStateValue)];

/// A block state in the palette of a Bedrock version. All versions share what they have in common.
///
/// Ported from: org/geysermc/geyser/registry/type/GeyserBedrockBlock.java
#[derive(Debug, Clone)]
pub struct BedrockBlock {
    pub runtime_id: i32,
    pub identifier: Arc<str>,
    pub states: Arc<BedrockBlockStates>,
}

impl BedrockBlock {
    pub fn state(&self, name: &str) -> Option<&BedrockBlockStateValue> {
        self.states.iter().find(|(it, _)| it == name).map(|(_, value)| value)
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
        Self { runtime_id: 0, identifier: "minecraft:air".into(), states: Arc::new([]) }
    }
}

/// How a Bedrock version shows the blocks of Java
///
/// Ported from: org/geysermc/geyser/registry/type/BlockMappings.java
#[derive(Debug, Clone, Default)]
pub struct BlockMappings {
    /// The runtime ID of every Java block state
    pub java_to_bedrock: Vec<i32>,
    /// The whole Bedrock palette, the index is the runtime ID
    pub bedrock_blocks: Vec<BedrockBlock>,
    pub bedrock_air: BedrockBlock,
    pub bedrock_water_id: i32,
    /// What a block is while a piston moves it
    pub bedrock_moving_block: BedrockBlock,
    /// The runtime IDs of item frames without a map, by whether they glow and their direction
    pub item_frames: HashMap<(bool, i32), u32>,
    /// The blocks that the client gets from us at the start of the game, with their network NBT.
    /// Those of Bedrock itself come first, then the custom ones.
    pub custom_block_properties: Vec<(String, Vec<u8>)>,
    /// The runtime IDs of the states of custom blocks, by identifier and properties
    pub custom_states: HashMap<(String, String), i32>,
}

impl BlockMappings {
    /// The runtime ID of a custom block. The properties are written as `name=value`, sorted by
    /// name and separated by a comma.
    ///
    /// Ported from: `BlockMappings.customBlockStateDefinitions`
    pub fn custom_state_id(&self, identifier: &str, properties: &str) -> Option<u32> {
        let key = (identifier.to_string(), properties.to_string());
        self.custom_states.get(&key).map(|id| *id as u32)
    }

    /// The runtime ID of a Java block state
    pub fn get_bedrock_block_id(&self, java_id: i32) -> i32 {
        usize::try_from(java_id)
            .ok()
            .and_then(|java_id| self.java_to_bedrock.get(java_id).copied())
            .unwrap_or(self.bedrock_air.runtime_id)
    }

    pub fn get_bedrock_block(&self, java_id: i32) -> &BedrockBlock {
        self.bedrock_blocks
            .get(self.get_bedrock_block_id(java_id) as usize)
            .unwrap_or(&self.bedrock_air)
    }

    /// The empty item frame that looks into a direction, as Java numbers them
    ///
    /// Ported from: `BlockMappings.getItemFrame` and `ItemFrameEntity.buildBlockDefinition`
    pub fn item_frame(&self, glow: bool, facing: Direction) -> Option<u32> {
        self.item_frames.get(&(glow, facing as i32)).copied()
    }
}
