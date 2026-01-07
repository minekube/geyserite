//! Common types used by registries
//!
//! Ported from: org/geysermc/geyser/registry/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/type

use std::collections::HashMap;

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
    /// Default block state ID for block items (Java block state)
    pub default_block_state_id: i32,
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

/// Particle mapping between Java and Bedrock
///
/// Based on Java's ParticleMapping
#[derive(Debug, Clone)]
pub struct ParticleMapping {
    /// Java particle type
    pub java_type: String,
    /// Bedrock particle identifier
    pub bedrock_identifier: String,
    /// Level event ID (if applicable)
    pub level_event_id: Option<i32>,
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
}

impl Default for BedrockBlock {
    fn default() -> Self {
        Self {
            runtime_id: 0,
            identifier: "minecraft:air".to_string(),
            waterlogged: false,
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
    /// Bedrock water block runtime ID
    pub bedrock_water_id: i32,
    /// Total number of Bedrock blocks
    pub bedrock_block_count: usize,
}

impl BlockMappings {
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
}
