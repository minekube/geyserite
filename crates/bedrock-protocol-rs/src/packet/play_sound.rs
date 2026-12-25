//! Play sound packet
//!
//! This packet has custom serialization logic (position * 8 scaling),
//! so it manually implements VersionedPacket rather than using the derive macro.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlaySoundPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlaySoundPacket.java
//!
//! Packet ID: 86

use bytes::{BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite, Vector3f};

/// Packet ID: 86
///
/// Plays a sound effect at a position in the world.
/// The position is encoded as a block position multiplied by 8 (fixed-point).
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlaySoundPacket.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaySoundPacket {
    /// Sound identifier (e.g., "mob.zombie.say")
    pub sound: String,

    /// Position where the sound plays (world coordinates)
    pub position: Vector3f,

    /// Volume of the sound (0.0 - 1.0+)
    pub volume: f32,

    /// Pitch of the sound (0.5 - 2.0 typically)
    pub pitch: f32,

    /// Number of times to loop the sound, added in v2168.
    pub loop_count: u32,

    /// Optional server-side sound instance handle, added in v975.
    pub server_sound_handle: Option<i64>,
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

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Sound name as length-prefixed string
        buf.write_string(&self.sound);

        // Position as block position * 8 (fixed-point representation)
        // This gives 1/8 block precision (0.125 blocks)
        let scaled_x = (self.position.x * 8.0) as i32;
        let scaled_y = (self.position.y * 8.0) as i32;
        let scaled_z = (self.position.z * 8.0) as i32;

        buf.write_var_int(scaled_x);
        buf.write_block_y(scaled_y, version);
        buf.write_var_int(scaled_z);

        // Volume and pitch as little-endian floats
        buf.write_float_le(self.volume);
        buf.write_float_le(self.pitch);

        if version >= 2168 {
            buf.write_unsigned_var_int(self.loop_count);
        }

        if version >= 975 {
            match self.server_sound_handle {
                Some(handle) => {
                    buf.put_u8(1);
                    buf.write_i64_le(handle);
                }
                None => buf.put_u8(0),
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Sound name
        let sound = buf.read_string()?;

        // Position (scaled by 8, need to divide)
        let scaled_x = buf.read_var_int()?;
        let scaled_y = buf.read_block_y(version)?;
        let scaled_z = buf.read_var_int()?;

        let position = Vector3f {
            x: scaled_x as f32 / 8.0,
            y: scaled_y as f32 / 8.0,
            z: scaled_z as f32 / 8.0,
        };

        // Volume and pitch
        let volume = buf.read_float_le()?;
        let pitch = buf.read_float_le()?;

        let loop_count = if version >= 2168 {
            buf.read_unsigned_var_int()?
        } else {
            0
        };

        let server_sound_handle = if version >= 975 {
            if buf.read_bool()? {
                Some(buf.read_i64_le()?)
            } else {
                None
            }
        } else {
            None
        };

        Ok(Self {
            sound,
            position,
            volume,
            pitch,
            loop_count,
            server_sound_handle,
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
            loop_count: 0,
            server_sound_handle: None,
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

    #[test]
    fn test_v975_server_sound_handle_boundary() {
        let packet = PlaySoundPacket {
            sound: "test".to_owned(),
            server_sound_handle: Some(42),
            ..Default::default()
        };
        let mut pre_v975 = BytesMut::new();
        packet.serialize(&mut pre_v975, 944).unwrap();
        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        assert_eq!(v975.len(), pre_v975.len() + 9);
        let decoded = PlaySoundPacket::deserialize(&mut v975.freeze(), 975).unwrap();
        assert_eq!(decoded.server_sound_handle, Some(42));
    }

    #[test]
    fn test_v2168_loop_count_boundary() {
        let packet = PlaySoundPacket {
            sound: "test".to_owned(),
            loop_count: 3,
            server_sound_handle: Some(42),
            ..Default::default()
        };
        let mut pre_v2168 = BytesMut::new();
        packet.serialize(&mut pre_v2168, 1001).unwrap();
        let mut v2168 = BytesMut::new();
        packet.serialize(&mut v2168, 2168).unwrap();
        assert_eq!(v2168.len(), pre_v2168.len() + 1);

        let decoded = PlaySoundPacket::deserialize(&mut v2168.freeze(), 2168).unwrap();
        assert_eq!(decoded.loop_count, 3);
        assert_eq!(decoded.server_sound_handle, Some(42));

        let decoded_pre = PlaySoundPacket::deserialize(&mut pre_v2168.freeze(), 1001).unwrap();
        assert_eq!(decoded_pre.loop_count, 0);
    }
}
