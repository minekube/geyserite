//! Request chunk radius packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RequestChunkRadiusPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RequestChunkRadiusPacket.java
//!
//! Packet ID: 69

use bytes::{Bytes, BytesMut};
use std::any::Any;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 69
///
/// Sent by the client to request a specific chunk radius (render distance).
/// The server responds with ChunkRadiusUpdatedPacket.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/RequestChunkRadiusPacket.java
#[derive(Debug, Clone, Default)]
pub struct RequestChunkRadiusPacket {
    /// The requested chunk radius in chunks
    pub radius: i32,
    /// Maximum chunk radius the client supports (since v582)
    pub max_radius: u8,
}

impl RequestChunkRadiusPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 69;

    /// Create a new RequestChunkRadiusPacket
    pub fn new(radius: i32) -> Self {
        Self {
            radius,
            max_radius: 0,
        }
    }

    /// Create a new RequestChunkRadiusPacket with max_radius (v582+)
    pub fn with_max_radius(radius: i32, max_radius: u8) -> Self {
        Self { radius, max_radius }
    }
}

impl BedrockPacket for RequestChunkRadiusPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::RequestChunkRadius
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for RequestChunkRadiusPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.radius);
        // max_radius added in v582
        if version >= 582 {
            buf.extend_from_slice(&[self.max_radius]);
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let radius = buf.read_var_int()?;
        let max_radius = if version >= 582 {
            if buf.is_empty() {
                return Err(ProtocolError::BufferUnderflow);
            }
            let val = buf[0];
            *buf = buf.slice(1..);
            val
        } else {
            0
        };
        Ok(Self { radius, max_radius })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let original = RequestChunkRadiusPacket::new(12);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RequestChunkRadiusPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.radius, 12);
        assert_eq!(decoded.max_radius, 0); // Not present in v291
    }

    #[test]
    fn test_roundtrip_v582() {
        let original = RequestChunkRadiusPacket::with_max_radius(12, 32);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 582).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RequestChunkRadiusPacket::deserialize(&mut read_buf, 582).unwrap();

        assert_eq!(decoded.radius, 12);
        assert_eq!(decoded.max_radius, 32);
    }

    #[test]
    fn test_various_radii() {
        for radius in [4, 8, 12, 16, 24, 32] {
            let original = RequestChunkRadiusPacket::new(radius);

            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 291).unwrap();

            let mut read_buf = buf.freeze();
            let decoded = RequestChunkRadiusPacket::deserialize(&mut read_buf, 291).unwrap();

            assert_eq!(decoded.radius, radius);
        }
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(RequestChunkRadiusPacket::packet_id(), 69);
        assert_eq!(RequestChunkRadiusPacket::PACKET_ID, 69);
    }
}
