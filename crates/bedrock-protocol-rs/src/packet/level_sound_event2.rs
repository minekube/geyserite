//! Level sound event 2 packet (deprecated)
//!
//! Second version of the sound event packet, deprecated since v786.
//! Adds the identifier field compared to LevelSoundEvent1Packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEvent2Packet.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelSoundEvent2Packet.java
//!
//! Serializers: v313
//!
//! Packet ID: 120
//!
//! @deprecated since v786 - Use LevelSoundEventPacket instead

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 120
///
/// Plays a sound event in the world. This is the second version of the sound
/// event packet that adds an identifier field for entity/block types.
///
/// @deprecated since v786 - Use LevelSoundEventPacket instead
///
/// ## Version History
/// - v313: Initial version (added identifier field compared to LevelSoundEvent1Packet)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEvent2Packet.java
#[derive(Debug, Clone, Default)]
pub struct LevelSoundEvent2Packet {
    /// Sound event ID (see sound_events module)
    pub sound: u8,
    /// Position where the sound plays
    pub position: Vector3f,
    /// Extra data for the sound (e.g., block runtime ID)
    pub extra_data: i32,
    /// Entity/block identifier (e.g., "minecraft:zombie")
    pub identifier: String,
    /// Whether this is a baby sound variant
    pub baby_sound: bool,
    /// Whether relative volume adjustment is disabled
    pub relative_volume_disabled: bool,
}

impl LevelSoundEvent2Packet {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 120;

    /// Create a new LevelSoundEvent2Packet
    pub fn new(sound: u8, position: Vector3f) -> Self {
        Self {
            sound,
            position,
            ..Default::default()
        }
    }

    /// Create a sound event at a position
    pub fn at(sound: u8, x: f32, y: f32, z: f32) -> Self {
        Self::new(sound, Vector3f::new(x, y, z))
    }

    /// Set the identifier
    pub fn with_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = identifier.into();
        self
    }
}

impl BedrockPacket for LevelSoundEvent2Packet {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for LevelSoundEvent2Packet {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Sound as single byte
        buf.put_u8(self.sound);

        // Position as floats
        buf.write_float_le(self.position.x);
        buf.write_float_le(self.position.y);
        buf.write_float_le(self.position.z);

        // Extra data as VarInt
        buf.write_var_int(self.extra_data);

        // Identifier as string (difference from LevelSoundEvent1)
        buf.write_string(&self.identifier);

        // Boolean flags
        buf.put_u8(if self.baby_sound { 1 } else { 0 });
        buf.put_u8(if self.relative_volume_disabled { 1 } else { 0 });

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let sound = buf.get_u8();

        let x = buf.read_float_le()?;
        let y = buf.read_float_le()?;
        let z = buf.read_float_le()?;
        let position = Vector3f { x, y, z };

        let extra_data = buf.read_var_int()?;
        let identifier = buf.read_string()?;

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let baby_sound = buf.get_u8() != 0;
        let relative_volume_disabled = buf.get_u8() != 0;

        Ok(Self {
            sound,
            position,
            extra_data,
            identifier,
            baby_sound,
            relative_volume_disabled,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let packet = LevelSoundEvent2Packet::at(67, 100.5, 64.0, -200.25)
            .with_identifier("minecraft:chest");

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEvent2Packet::deserialize(&mut read_buf, 313).unwrap();

        assert_eq!(decoded.sound, 67);
        assert_eq!(decoded.position.x, 100.5);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.25);
        assert_eq!(decoded.identifier, "minecraft:chest");
        assert!(!decoded.baby_sound);
        assert!(!decoded.relative_volume_disabled);
    }

    #[test]
    fn test_roundtrip_with_baby() {
        let mut packet = LevelSoundEvent2Packet::at(10, 0.0, 64.0, 0.0)
            .with_identifier("minecraft:zombie");
        packet.baby_sound = true;
        packet.extra_data = 123;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEvent2Packet::deserialize(&mut read_buf, 313).unwrap();

        assert_eq!(decoded.sound, 10);
        assert_eq!(decoded.identifier, "minecraft:zombie");
        assert!(decoded.baby_sound);
        assert_eq!(decoded.extra_data, 123);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(LevelSoundEvent2Packet::PACKET_ID, 120);
        assert_eq!(LevelSoundEvent2Packet::packet_id(), 120);
    }
}
