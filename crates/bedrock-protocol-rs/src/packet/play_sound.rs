//! Play sound packet
//!
//! This packet has custom serialization logic (position * 8 scaling),
//! so it manually implements VersionedPacket rather than using the derive macro.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlaySoundPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlaySoundPacket.java
//!
//! Packet ID: 86

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// 3D position as floats
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Vector3f {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vector3f {
    /// Create a new Vector3f
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }
}

/// Packet ID: 86
///
/// Plays a sound effect at a position in the world.
/// The position is encoded as a block position multiplied by 8 (fixed-point).
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlaySoundPacket.java
#[derive(Debug, Clone, Default)]
pub struct PlaySoundPacket {
    /// Sound identifier (e.g., "mob.zombie.say")
    pub sound: String,

    /// Position where the sound plays (world coordinates)
    pub position: Vector3f,

    /// Volume of the sound (0.0 - 1.0+)
    pub volume: f32,

    /// Pitch of the sound (0.5 - 2.0 typically)
    pub pitch: f32,
}

impl BedrockPacket for PlaySoundPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::PlaySound
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PlaySoundPacket {
    fn packet_id() -> u32 {
        86
    }

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        // Sound name as length-prefixed string
        buf.write_string(&self.sound);

        // Position as block position * 8 (fixed-point representation)
        // This gives 1/8 block precision (0.125 blocks)
        let scaled_x = (self.position.x * 8.0) as i32;
        let scaled_y = (self.position.y * 8.0) as u32;
        let scaled_z = (self.position.z * 8.0) as i32;

        buf.write_var_int(scaled_x);
        buf.write_unsigned_var_int(scaled_y);
        buf.write_var_int(scaled_z);

        // Volume and pitch as little-endian floats
        buf.write_float_le(self.volume);
        buf.write_float_le(self.pitch);

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        // Sound name
        let sound = buf.read_string()?;

        // Position (scaled by 8, need to divide)
        let scaled_x = buf.read_var_int()?;
        let scaled_y = buf.read_unsigned_var_int()?;
        let scaled_z = buf.read_var_int()?;

        let position = Vector3f {
            x: scaled_x as f32 / 8.0,
            y: scaled_y as f32 / 8.0,
            z: scaled_z as f32 / 8.0,
        };

        // Volume and pitch
        let volume = buf.read_float_le()?;
        let pitch = buf.read_float_le()?;

        Ok(Self {
            sound,
            position,
            volume,
            pitch,
        })
    }
}

impl PlaySoundPacket {
    /// Create a new PlaySoundPacket
    pub fn new(sound: impl Into<String>, position: Vector3f, volume: f32, pitch: f32) -> Self {
        Self {
            sound: sound.into(),
            position,
            volume,
            pitch,
        }
    }

    /// Create a PlaySoundPacket at a specific coordinate
    pub fn at(sound: impl Into<String>, x: f32, y: f32, z: f32, volume: f32, pitch: f32) -> Self {
        Self::new(sound, Vector3f::new(x, y, z), volume, pitch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_play_sound_roundtrip() {
        let original = PlaySoundPacket::at("mob.zombie.say", 100.5, 64.0, -200.25, 1.0, 1.0);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlaySoundPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.sound, "mob.zombie.say");
        // Allow small floating point error due to fixed-point encoding
        assert!((decoded.position.x - 100.5).abs() < 0.125);
        assert!((decoded.position.y - 64.0).abs() < 0.125);
        assert!((decoded.position.z - (-200.25)).abs() < 0.125);
        assert_eq!(decoded.volume, 1.0);
        assert_eq!(decoded.pitch, 1.0);
    }

    #[test]
    fn test_play_sound_position_precision() {
        // Test that we get 1/8 block precision
        let original = PlaySoundPacket::at("test.sound", 0.125, 0.25, 0.375, 0.5, 2.0);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlaySoundPacket::deserialize(&mut read_buf, 291).unwrap();

        // These should be exact since they're multiples of 0.125
        assert_eq!(decoded.position.x, 0.125);
        assert_eq!(decoded.position.y, 0.25);
        assert_eq!(decoded.position.z, 0.375);
    }
}
