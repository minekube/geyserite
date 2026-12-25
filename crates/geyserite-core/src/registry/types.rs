//! Common types used by registries
//!
//! Ported from: org/geysermc/geyser/registry/type/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/registry/type

use std::collections::BTreeMap;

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
    /// The same, but not changed by a custom block that takes the place of the item's block
    pub vanilla_bedrock_identifier: String,
    /// Java item identifier
    pub java_identifier: String,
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
    /// The key of the name, for items that Bedrock has no name for
    pub translation_string: Option<String>,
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
