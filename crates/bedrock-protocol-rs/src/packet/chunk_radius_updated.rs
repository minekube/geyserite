//! Chunk radius updated packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ChunkRadiusUpdatedPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ChunkRadiusUpdatedPacket.java
//!
//! Packet ID: 70

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 70
///
/// Sent by the server to confirm the client's requested chunk radius.
/// This is in response to RequestChunkRadiusPacket.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ChunkRadiusUpdatedPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 70, internal = true)]
pub struct ChunkRadiusUpdatedPacket {
    /// The confirmed chunk radius (in chunks)
    /// Uses signed VarInt encoding
    pub radius: i32,
}

impl ChunkRadiusUpdatedPacket {
    /// Create a new ChunkRadiusUpdatedPacket
    pub fn new(radius: i32) -> Self {
        Self { radius }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_roundtrip() {
        let original = ChunkRadiusUpdatedPacket::new(12);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ChunkRadiusUpdatedPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.radius, 12);
    }

    #[test]
    fn test_various_radii() {
        for radius in [4, 8, 12, 16, 24, 32] {
            let original = ChunkRadiusUpdatedPacket::new(radius);

            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 291).unwrap();

            let mut read_buf = buf.freeze();
            let decoded = ChunkRadiusUpdatedPacket::deserialize(&mut read_buf, 291).unwrap();

            assert_eq!(decoded.radius, radius);
        }
    }
}
