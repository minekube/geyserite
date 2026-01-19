//! Level sound event 1 packet (deprecated)
//!
//! Older version of the sound event packet, deprecated since v786.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEvent1Packet.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelSoundEvent1Packet.java
//!
//! Serializers: v291
//!
//! Packet ID: 24
//!
//! @deprecated since v786 - Use LevelSoundEventPacket instead

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 24
///
/// Plays a sound event in the world. This is an older version of the sound
/// event packet that uses a u8 for the sound ID and VarInt for pitch.
///
/// @deprecated since v786 - Use LevelSoundEventPacket instead
///
/// ## Version History
/// - v291: Initial version (sound as byte, pitch as VarInt)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelSoundEvent1Packet.java
#[derive(Debug, Clone, Default)]
pub struct LevelSoundEvent1Packet {
    /// Sound event ID (see sound_events module)
    pub sound: u8,
    /// Position where the sound plays
    pub position: Vector3f,
    /// Extra data for the sound (e.g., block runtime ID)
    pub extra_data: i32,
    /// Pitch of the sound (encoded as VarInt)
    pub pitch: i32,
    /// Whether this is a baby sound variant
    pub baby_sound: bool,
    /// Whether relative volume adjustment is disabled
    pub relative_volume_disabled: bool,
}

impl LevelSoundEvent1Packet {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 24;

    /// Create a new LevelSoundEvent1Packet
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
}

impl BedrockPacket for LevelSoundEvent1Packet {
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

impl VersionedPacket for LevelSoundEvent1Packet {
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

        // Extra data and pitch as VarInt
        buf.write_var_int(self.extra_data);
        buf.write_var_int(self.pitch);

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
        let pitch = buf.read_var_int()?;

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let baby_sound = buf.get_u8() != 0;
        let relative_volume_disabled = buf.get_u8() != 0;

        Ok(Self {
            sound,
            position,
            extra_data,
            pitch,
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
        let mut packet = LevelSoundEvent1Packet::at(67, 100.5, 64.0, -200.25); // CHEST_OPEN
        packet.extra_data = 42;
        packet.pitch = 100;
        packet.baby_sound = true;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelSoundEvent1Packet::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.sound, 67);
        assert_eq!(decoded.position.x, 100.5);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.25);
        assert_eq!(decoded.extra_data, 42);
        assert_eq!(decoded.pitch, 100);
        assert!(decoded.baby_sound);
        assert!(!decoded.relative_volume_disabled);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(LevelSoundEvent1Packet::PACKET_ID, 24);
        assert_eq!(LevelSoundEvent1Packet::packet_id(), 24);
    }
}
