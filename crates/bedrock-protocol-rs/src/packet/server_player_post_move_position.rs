//! Server player post move position packet
//!
//! Sent after player movement to sync position.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerPlayerPostMovePositionPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerPlayerPostMovePositionPacket.java
//!
//! Packet ID: 16 (since v630)

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::Vector3f;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 16
///
/// Sent by the server after processing player movement to sync position.
///
/// @since v630
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerPlayerPostMovePositionPacket.java
#[derive(Debug, Clone, Default)]
pub struct ServerPlayerPostMovePositionPacket {
    /// Player position after movement processing
    pub position: Vector3f,
}

impl BedrockPacket for ServerPlayerPostMovePositionPacket {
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

impl VersionedPacket for ServerPlayerPostMovePositionPacket {
    fn packet_id() -> u32 {
        16
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_float_le(self.position.x);
        buf.write_float_le(self.position.y);
        buf.write_float_le(self.position.z);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let x = buf.read_float_le()?;
        let y = buf.read_float_le()?;
        let z = buf.read_float_le()?;

        Ok(Self {
            position: Vector3f { x, y, z },
        })
    }
}

impl ServerPlayerPostMovePositionPacket {
    /// Create a new packet with position
    pub fn new(position: Vector3f) -> Self {
        Self { position }
    }

    /// Create a new packet from coordinates
    pub fn from_coords(x: f32, y: f32, z: f32) -> Self {
        Self {
            position: Vector3f { x, y, z },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_player_post_move_position_roundtrip() {
        let original = ServerPlayerPostMovePositionPacket::from_coords(100.5, 64.0, -200.25);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 630).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerPlayerPostMovePositionPacket::deserialize(&mut read_buf, 630).unwrap();

        assert_eq!(decoded.position.x, 100.5);
        assert_eq!(decoded.position.y, 64.0);
        assert_eq!(decoded.position.z, -200.25);
    }

    #[test]
    fn test_zero_position() {
        let original = ServerPlayerPostMovePositionPacket::default();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 630).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerPlayerPostMovePositionPacket::deserialize(&mut read_buf, 630).unwrap();

        assert_eq!(decoded.position.x, 0.0);
        assert_eq!(decoded.position.y, 0.0);
        assert_eq!(decoded.position.z, 0.0);
    }
}
