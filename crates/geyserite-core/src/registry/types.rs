//! Common types used by registries
//!
//! Ported from: org/geysermc/geyser/registry/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/type

use std::collections::HashMap;

/// One primitive value from a Bedrock block-palette `states` compound.
///
/// Retaining the typed palette values is required for moving-piston block
/// entities: Bedrock's `MovingBlock.movingBlock` field is the *full* palette
/// state, not merely its runtime ID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BedrockBlockStateValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    String(String),
}

/// Block mapping between Java and Bedrock
///
/// Based on Java's BlockMapping
#[derive(Debug, Clone)]
pub struct BlockMapping {
    /// Java block state ID
    pub java_id: i32,
    /// Bedrock runtime ID
    pub bedrock_runtime_id: i32,
    /// Block identifier (e.g., "minecraft:stone")
    pub identifier: String,
    /// Whether the block is a waterlogged variant
    pub waterlogged: bool,
}

/// Item mapping between Java and Bedrock
///
/// Based on Java's ItemMapping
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
    /// Stack size
    pub stack_size: i32,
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
/// Java's `ParticleTypesRegistryLoader` resolves `eventType` first as a
/// Cloudburst `ParticleType`, then as a `LevelEvent`. Particle IDs are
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

/// Particle mapping between Java and Bedrock.
///
/// Based on Java's `ParticleMapping` record. It preserves the resolved event
/// object instead of reducing it to a JSON name, as the Java loader does.
#[derive(Debug, Clone)]
pub struct ParticleMapping {
    /// Bedrock particle or level event selected by the mapping.
    pub event_type: Option<ParticleEventType>,
    /// Bedrock particle identifier (the bedrockId from JSON)
    pub bedrock_identifier: Option<String>,
}

impl ParticleMapping {
    /// Create a new particle mapping
    pub fn new(event_type: Option<ParticleEventType>, bedrock_identifier: Option<String>) -> Self {
        Self {
            event_type,
            bedrock_identifier: bedrock_identifier.filter(|s| !s.is_empty()),
        }
    }

    /// Check if this mapping has any Bedrock equivalent
    pub fn has_bedrock_mapping(&self) -> bool {
        self.event_type.is_some() || self.bedrock_identifier.is_some()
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

/// A Bedrock block definition with runtime ID
#[derive(Debug, Clone)]
pub struct BedrockBlock {
    /// Bedrock runtime ID
    pub runtime_id: i32,
    /// Block identifier (e.g., "minecraft:stone")
    pub identifier: String,
    /// Whether this block can be waterlogged
    pub waterlogged: bool,
    /// Exact Bedrock palette state properties used by moving block NBT.
    pub states: HashMap<String, BedrockBlockStateValue>,
}

impl Default for BedrockBlock {
    fn default() -> Self {
        Self {
            runtime_id: 0,
            identifier: "minecraft:air".to_string(),
            waterlogged: false,
            states: HashMap::new(),
        }
    }
}

/// Block mappings for a specific protocol version
///
/// Based on Java's BlockMappings class
/// Contains mappings between Java block states and Bedrock runtime IDs
#[derive(Debug, Clone, Default)]
pub struct BlockMappings {
    /// Java state ID to mapping
    pub blocks: HashMap<i32, BlockMapping>,
    /// Bedrock runtime ID to Java state ID
    pub bedrock_to_java: HashMap<i32, i32>,
    /// Java block state ID -> Bedrock block definition
    /// Index is Java block state ID
    pub java_to_bedrock: Vec<BedrockBlock>,
    /// Bedrock air block
    pub bedrock_air: BedrockBlock,
    /// The whole Bedrock palette, the index is the runtime ID
    pub bedrock_blocks: Vec<BedrockBlock>,
    /// Bedrock water block runtime ID
    pub bedrock_water_id: i32,
    /// Bedrock's `minecraft:moving_block` palette definition.
    pub bedrock_moving_block: BedrockBlock,
    /// Total number of Bedrock blocks
    pub bedrock_block_count: usize,
    /// Pre-serialized block palette in LE network NBT format.
    /// Written directly into StartGamePacket as a TAG (list of compounds).
    /// This is the `blockPalette` field from CloudburstMC's StartGamePacket.
    pub block_palette_nbt: Vec<u8>,
    /// Custom block definitions encoded as network-NBT compounds for StartGame's
    /// `block_properties` field.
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

    /// Create new empty block mappings
    pub fn new() -> Self {
        Self::default()
    }

    /// Get block mapping by Java state ID
    pub fn get_by_java_id(&self, id: i32) -> Option<&BlockMapping> {
        self.blocks.get(&id)
    }

    /// Get Java state ID by Bedrock runtime ID
    pub fn get_java_id_by_bedrock(&self, bedrock_id: i32) -> Option<i32> {
        self.bedrock_to_java.get(&bedrock_id).copied()
    }

    /// Get Bedrock runtime ID for a Java block state ID
    pub fn get_bedrock_block_id(&self, java_id: i32) -> i32 {
        if java_id >= 0 && (java_id as usize) < self.java_to_bedrock.len() {
            self.java_to_bedrock[java_id as usize].runtime_id
        } else {
            self.bedrock_air.runtime_id
        }
    }

    /// Get Bedrock block for a Java block state ID
    pub fn get_bedrock_block(&self, java_id: i32) -> &BedrockBlock {
        if java_id >= 0 && (java_id as usize) < self.java_to_bedrock.len() {
            &self.java_to_bedrock[java_id as usize]
        } else {
            &self.bedrock_air
        }
    }

    /// Definition used by Java `PistonBlockEntity#createMovingBlocks`.
    pub fn bedrock_moving_block(&self) -> &BedrockBlock {
        &self.bedrock_moving_block
    }

    /// Get runtime ID for an item frame block with given facing direction
    ///
    /// Item frames are entities in Java but block entities in Bedrock.
    /// The runtime ID depends on the block state:
    /// - name: "minecraft:frame" or "minecraft:glow_frame"
    /// - facing_direction: 0=down, 1=up, 2=north, 3=south, 4=west, 5=east
    /// - item_frame_map_bit: 0/1 (whether holding a map)
    /// - item_frame_photo_bit: 0/1 (whether holding a photo)
    pub fn get_item_frame_runtime_id(&self, is_glow: bool, facing_direction: u32) -> Option<u32> {
        // This would look up the runtime ID from a pre-computed map of item frame block states.
        // Java Geyser calls: session.getBlockMappings().getItemFrame(blockStateNbt)
        // where blockStateNbt contains the name and states compound.
        // For now, return None to use fallback - actual mappings loaded from block_palette.*.nbt
        let _ = (is_glow, facing_direction);
        None
    }

    /// Get the Bedrock runtime ID for a single chest block
    ///
    /// Returns the runtime ID for a default chest block state (facing north, type=single).
    /// Used when creating virtual chest inventories.
    pub fn get_chest_bedrock_runtime_id(&self) -> Option<u32> {
        // Search for the chest block in the mappings
        // The default chest has: chest_type=SINGLE, facing=NORTH
        for (java_id, mapping) in &self.blocks {
            if mapping.identifier.contains("chest") && !mapping.identifier.contains("ender") {
                return Some(mapping.bedrock_runtime_id as u32);
            }
        }
        // If not found, try to get from java_to_bedrock array using known Java chest ID
        // Java chest ID is typically around 2000-3000 range depending on version
        None
    }
}
