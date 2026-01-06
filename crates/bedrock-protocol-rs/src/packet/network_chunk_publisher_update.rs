//! Network chunk publisher update packet
//!
//! Tells the client which chunks should be visible based on the player's position.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/NetworkChunkPublisherUpdatePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/NetworkChunkPublisherUpdatePacket.java
//!
//! Packet ID: 121 (varies by version)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// 3D position as integers (block coordinates)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BlockPos {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl BlockPos {
    pub fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
}

/// 2D chunk position
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    pub fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }
}

/// Packet ID: 121
///
/// Updates the client's chunk rendering center and radius. Also indicates
/// which chunks have been saved and need to be requested by the client
/// when client chunk generation is enabled.
///
/// ## Version History
/// - v313: Base format (position, radius)
/// - v544: Added savedChunks list for client chunk generation
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/NetworkChunkPublisherUpdatePacket.java
#[derive(Debug, Clone, Default)]
pub struct NetworkChunkPublisherUpdatePacket {
    /// Center position for chunk publishing (block coordinates)
    pub position: BlockPos,

    /// Radius in blocks for chunk visibility
    pub radius: u32,

    /// List of saved chunk positions (v544+)
    /// Used when client chunk generation is enabled
    pub saved_chunks: Vec<ChunkPos>,
}

impl BedrockPacket for NetworkChunkPublisherUpdatePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // Not in enum yet
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for NetworkChunkPublisherUpdatePacket {
    fn packet_id() -> u32 {
        121
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Position as signed varints
        buf.write_var_int(self.position.x);
        buf.write_var_int(self.position.y);
        buf.write_var_int(self.position.z);

        // Radius as unsigned varint
        buf.write_unsigned_var_int(self.radius);

        // v544+: savedChunks array
        if version >= 544 {
            // Array length as LE i32
            buf.put_i32_le(self.saved_chunks.len() as i32);

            // Each chunk position as varint pairs
            for chunk in &self.saved_chunks {
                buf.write_var_int(chunk.x);
                buf.write_var_int(chunk.z);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Position as signed varints
        let x = buf.read_var_int()?;
        let y = buf.read_var_int()?;
        let z = buf.read_var_int()?;
        let position = BlockPos { x, y, z };

        // Radius as unsigned varint
        let radius = buf.read_unsigned_var_int()?;

        // v544+: savedChunks array
        let saved_chunks = if version >= 544 && buf.remaining() >= 4 {
            let count = buf.get_i32_le();
            let mut chunks = Vec::with_capacity(count.max(0) as usize);

            for _ in 0..count {
                let chunk_x = buf.read_var_int()?;
                let chunk_z = buf.read_var_int()?;
                chunks.push(ChunkPos::new(chunk_x, chunk_z));
            }

            chunks
        } else {
            Vec::new()
        };

        Ok(Self {
            position,
            radius,
            saved_chunks,
        })
    }
}

impl NetworkChunkPublisherUpdatePacket {
    /// Create a new chunk publisher update
    pub fn new(position: BlockPos, radius: u32) -> Self {
        Self {
            position,
            radius,
            saved_chunks: Vec::new(),
        }
    }

    /// Create with position coordinates
    pub fn at(x: i32, y: i32, z: i32, radius: u32) -> Self {
        Self::new(BlockPos::new(x, y, z), radius)
    }

    /// Add a saved chunk position
    pub fn with_saved_chunk(mut self, x: i32, z: i32) -> Self {
        self.saved_chunks.push(ChunkPos::new(x, z));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chunk_publisher_roundtrip_v313() {
        let original = NetworkChunkPublisherUpdatePacket::at(100, 64, -200, 256);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = NetworkChunkPublisherUpdatePacket::deserialize(&mut read_buf, 313).unwrap();

        assert_eq!(decoded.position.x, 100);
        assert_eq!(decoded.position.y, 64);
        assert_eq!(decoded.position.z, -200);
        assert_eq!(decoded.radius, 256);
        assert!(decoded.saved_chunks.is_empty());
    }

    #[test]
    fn test_chunk_publisher_roundtrip_v544() {
        let original = NetworkChunkPublisherUpdatePacket::at(0, 64, 0, 512)
            .with_saved_chunk(0, 0)
            .with_saved_chunk(1, 0)
            .with_saved_chunk(0, 1);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 544).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = NetworkChunkPublisherUpdatePacket::deserialize(&mut read_buf, 544).unwrap();

        assert_eq!(decoded.position.x, 0);
        assert_eq!(decoded.radius, 512);
        assert_eq!(decoded.saved_chunks.len(), 3);
        assert_eq!(decoded.saved_chunks[0], ChunkPos::new(0, 0));
        assert_eq!(decoded.saved_chunks[1], ChunkPos::new(1, 0));
        assert_eq!(decoded.saved_chunks[2], ChunkPos::new(0, 1));
    }

    #[test]
    fn test_negative_coordinates() {
        let original = NetworkChunkPublisherUpdatePacket::at(-1000, -64, 1000, 128);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = NetworkChunkPublisherUpdatePacket::deserialize(&mut read_buf, 313).unwrap();

        assert_eq!(decoded.position.x, -1000);
        assert_eq!(decoded.position.y, -64);
        assert_eq!(decoded.position.z, 1000);
    }
}
