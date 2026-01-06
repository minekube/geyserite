//! Change dimension packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ChangeDimensionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ChangeDimensionPacket.java
//!
//! Serializers:
//! - v291: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/ChangeDimensionSerializer_v291.java
//! - v712: org/cloudburstmc/protocol/bedrock/codec/v712/serializer/ChangeDimensionSerializer_v712.java
//!
//! Packet ID: 61
//!
//! Tier 2 packet: Has optional field in v712+.
//! - v291: dimension, position, respawn
//! - v712: adds loadingScreenId (optional i32)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::play_sound::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 61
///
/// Sent when the player changes dimension (e.g., going to the Nether or End).
///
/// ## Version History
/// - v291: Base format (dimension, position, respawn)
/// - v712: Added optional loading screen ID
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ChangeDimensionPacket.java
#[derive(Debug, Clone, Default)]
pub struct ChangeDimensionPacket {
    /// Target dimension ID
    /// - 0: Overworld
    /// - 1: Nether
    /// - 2: End
    pub dimension: i32,

    /// Spawn position in the target dimension
    pub position: Vector3f,

    /// Whether this is a respawn (death-based dimension change)
    pub respawn: bool,

    /// Optional loading screen ID (v712+)
    /// Used for custom loading screens
    pub loading_screen_id: Option<i32>,
}

impl ChangeDimensionPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 61;

    /// Create a new ChangeDimensionPacket
    pub fn new(dimension: i32, position: Vector3f, respawn: bool) -> Self {
        Self {
            dimension,
            position,
            respawn,
            loading_screen_id: None,
        }
    }

    /// Create a dimension change to the Overworld
    pub fn to_overworld(position: Vector3f, respawn: bool) -> Self {
        Self::new(0, position, respawn)
    }

    /// Create a dimension change to the Nether
    pub fn to_nether(position: Vector3f, respawn: bool) -> Self {
        Self::new(1, position, respawn)
    }

    /// Create a dimension change to the End
    pub fn to_end(position: Vector3f, respawn: bool) -> Self {
        Self::new(2, position, respawn)
    }

    /// Create with a loading screen ID (v712+)
    pub fn with_loading_screen(dimension: i32, position: Vector3f, respawn: bool, loading_screen_id: i32) -> Self {
        Self {
            dimension,
            position,
            respawn,
            loading_screen_id: Some(loading_screen_id),
        }
    }
}

impl BedrockPacket for ChangeDimensionPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ChangeDimension
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ChangeDimensionPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Dimension (signed VarInt)
        buf.write_var_int(self.dimension);

        // Position (Vector3f - 3 floats LE)
        buf.write_float_le(self.position.x);
        buf.write_float_le(self.position.y);
        buf.write_float_le(self.position.z);

        // Respawn flag
        buf.write_bool(self.respawn);

        // v712+: Optional loading screen ID
        if version >= 712 {
            match self.loading_screen_id {
                Some(id) => {
                    buf.write_bool(true);
                    buf.put_i32_le(id);
                }
                None => {
                    buf.write_bool(false);
                }
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Dimension (signed VarInt)
        let dimension = buf.read_var_int()?;

        // Position (Vector3f - 3 floats LE)
        let x = buf.read_float_le()?;
        let y = buf.read_float_le()?;
        let z = buf.read_float_le()?;
        let position = Vector3f { x, y, z };

        // Respawn flag
        let respawn = buf.read_bool()?;

        // v712+: Optional loading screen ID
        let loading_screen_id = if version >= 712 {
            let present = buf.read_bool()?;
            if present {
                if buf.remaining() < 4 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                Some(buf.get_i32_le())
            } else {
                None
            }
        } else {
            None
        };

        Ok(Self {
            dimension,
            position,
            respawn,
            loading_screen_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let original = ChangeDimensionPacket::to_nether(
            Vector3f::new(100.5, 64.0, -200.25),
            false,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ChangeDimensionPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.dimension, 1);
        assert!((decoded.position.x - 100.5).abs() < f32::EPSILON);
        assert!((decoded.position.y - 64.0).abs() < f32::EPSILON);
        assert!((decoded.position.z - (-200.25)).abs() < f32::EPSILON);
        assert!(!decoded.respawn);
        assert!(decoded.loading_screen_id.is_none());
    }

    #[test]
    fn test_roundtrip_v712_without_loading_screen() {
        let original = ChangeDimensionPacket::to_end(
            Vector3f::new(0.0, 100.0, 0.0),
            true,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ChangeDimensionPacket::deserialize(&mut read_buf, 712).unwrap();

        assert_eq!(decoded.dimension, 2);
        assert!(decoded.respawn);
        assert!(decoded.loading_screen_id.is_none());
    }

    #[test]
    fn test_roundtrip_v712_with_loading_screen() {
        let original = ChangeDimensionPacket::with_loading_screen(
            0,
            Vector3f::new(50.0, 70.0, 50.0),
            false,
            12345,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ChangeDimensionPacket::deserialize(&mut read_buf, 712).unwrap();

        assert_eq!(decoded.dimension, 0);
        assert!(!decoded.respawn);
        assert_eq!(decoded.loading_screen_id, Some(12345));
    }

    #[test]
    fn test_dimension_helpers() {
        let overworld = ChangeDimensionPacket::to_overworld(Vector3f::default(), false);
        let nether = ChangeDimensionPacket::to_nether(Vector3f::default(), false);
        let end = ChangeDimensionPacket::to_end(Vector3f::default(), false);

        assert_eq!(overworld.dimension, 0);
        assert_eq!(nether.dimension, 1);
        assert_eq!(end.dimension, 2);
    }
}
