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
