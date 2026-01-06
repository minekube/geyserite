//! Spawn particle effect packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SpawnParticleEffectPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SpawnParticleEffectPacket.java
//!
//! Packet ID: 118

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::packet::play_sound::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 118
///
/// Sent to spawn a particle effect at a position in the world.
///
/// ## Version History
/// - v313: Base format (dimensionId, position, identifier)
/// - v332: Added uniqueEntityId
/// - v503: Added molangVariablesJson (optional)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SpawnParticleEffectPacket.java
#[derive(Debug, Clone, Default)]
pub struct SpawnParticleEffectPacket {
    /// The dimension ID where the particle spawns
    pub dimension_id: u8,

    /// The unique entity ID to attach the particle to (-1 for world)
    /// Added in v332
    pub unique_entity_id: i64,

    /// The position to spawn the particle
    pub position: Vector3f,

    /// The particle effect identifier (e.g., "minecraft:explosion_particle")
    pub identifier: String,

    /// Optional MoLang variables JSON for the particle
    /// Added in v503
    pub molang_variables_json: Option<String>,
}

impl SpawnParticleEffectPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 118;

    /// Create a new SpawnParticleEffectPacket
    pub fn new(dimension_id: u8, position: Vector3f, identifier: impl Into<String>) -> Self {
        Self {
            dimension_id,
            unique_entity_id: -1,
            position,
            identifier: identifier.into(),
            molang_variables_json: None,
        }
    }

    /// Create a particle attached to an entity
    pub fn attached_to_entity(
        dimension_id: u8,
        unique_entity_id: i64,
        position: Vector3f,
        identifier: impl Into<String>,
    ) -> Self {
        Self {
            dimension_id,
            unique_entity_id,
            position,
            identifier: identifier.into(),
            molang_variables_json: None,
        }
    }
}

impl VersionedPacket for SpawnParticleEffectPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.put_u8(self.dimension_id);

        // uniqueEntityId added in v332
        if version >= 332 {
            buf.write_var_long(self.unique_entity_id);
        }

        buf.put_f32_le(self.position.x);
        buf.put_f32_le(self.position.y);
        buf.put_f32_le(self.position.z);

        buf.write_string(&self.identifier);

        // molangVariablesJson added in v503
        if version >= 503 {
            if let Some(ref json) = self.molang_variables_json {
                buf.put_u8(1); // present
                buf.write_string(json);
            } else {
                buf.put_u8(0); // not present
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let dimension_id = buf.get_u8();

        let unique_entity_id = if version >= 332 {
            buf.read_var_long()?
        } else {
            -1
        };

        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let position = Vector3f {
            x: buf.get_f32_le(),
            y: buf.get_f32_le(),
            z: buf.get_f32_le(),
        };

        let identifier = buf.read_string()?;

        let molang_variables_json = if version >= 503 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            if buf.get_u8() != 0 {
                Some(buf.read_string()?)
            } else {
                None
            }
        } else {
            None
        };

        Ok(Self {
            dimension_id,
            unique_entity_id,
            position,
            identifier,
            molang_variables_json,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v313() {
        let original = SpawnParticleEffectPacket::new(
            0,
            Vector3f::new(100.0, 64.0, 200.0),
            "minecraft:explosion_particle",
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SpawnParticleEffectPacket::deserialize(&mut read_buf, 313).unwrap();

        assert_eq!(decoded.dimension_id, 0);
        assert_eq!(decoded.identifier, "minecraft:explosion_particle");
        assert_eq!(decoded.unique_entity_id, -1);
    }

    #[test]
    fn test_roundtrip_v332() {
        let original = SpawnParticleEffectPacket::attached_to_entity(
            1,
            12345,
            Vector3f::new(0.0, 100.0, 0.0),
            "minecraft:heart_particle",
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 332).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SpawnParticleEffectPacket::deserialize(&mut read_buf, 332).unwrap();

        assert_eq!(decoded.dimension_id, 1);
        assert_eq!(decoded.unique_entity_id, 12345);
        assert_eq!(decoded.identifier, "minecraft:heart_particle");
    }

    #[test]
    fn test_roundtrip_v503_with_molang() {
        let mut original = SpawnParticleEffectPacket::new(
            0,
            Vector3f::new(0.0, 0.0, 0.0),
            "custom:particle",
        );
        original.molang_variables_json = Some("{\"color\": \"red\"}".to_string());

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 503).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SpawnParticleEffectPacket::deserialize(&mut read_buf, 503).unwrap();

        assert_eq!(decoded.molang_variables_json, Some("{\"color\": \"red\"}".to_string()));
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(SpawnParticleEffectPacket::packet_id(), 118);
    }
}
