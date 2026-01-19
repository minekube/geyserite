//! LevelChunkPacket - sends chunk data to the client
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelChunkPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelChunkPacket.java
//!
//! Packet ID: 58

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Level chunk packet - sends chunk data to the client
///
/// This packet sends a full chunk's worth of block and biome data.
/// The format follows Bedrock's chunk encoding:
/// - Chunk position and dimension
/// - Sub-chunk count (number of 16x16x16 sections)
/// - Optional caching information
/// - Raw chunk data (sections + biomes + border blocks + block entities)
#[derive(Clone, Debug, Default)]
pub struct LevelChunkPacket {
    /// Chunk X coordinate
    pub chunk_x: i32,
    /// Chunk Z coordinate
    pub chunk_z: i32,
    /// Dimension ID (0=overworld, 1=nether, 2=end)
    pub dimension_id: i32,
    /// Number of sub-chunks (16x16x16 sections)
    pub sub_chunk_count: u32,
    /// Whether chunk caching is enabled
    pub cache_enabled: bool,
    /// Cache blob hashes (if caching is enabled)
    pub cache_blobs: Vec<u64>,
    /// Raw chunk data (sections, biomes, border blocks, block entities)
    pub data: Vec<u8>,
}

impl LevelChunkPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 58;

    /// Create a new LevelChunkPacket
    pub fn new(
        chunk_x: i32,
        chunk_z: i32,
        dimension_id: i32,
        sub_chunk_count: u32,
        data: Vec<u8>,
    ) -> Self {
        Self {
            chunk_x,
            chunk_z,
            dimension_id,
            sub_chunk_count,
            cache_enabled: false,
            cache_blobs: Vec::new(),
            data,
        }
    }

    /// Create a new LevelChunkPacket with caching enabled
    pub fn with_cache(
        chunk_x: i32,
        chunk_z: i32,
        dimension_id: i32,
        sub_chunk_count: u32,
        cache_blobs: Vec<u64>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            chunk_x,
            chunk_z,
            dimension_id,
            sub_chunk_count,
            cache_enabled: true,
            cache_blobs,
            data,
        }
    }
}

impl BedrockPacket for LevelChunkPacket {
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

impl VersionedPacket for LevelChunkPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write chunk position as VarInts
        buf.write_var_int(self.chunk_x);
        buf.write_var_int(self.chunk_z);

        // Write dimension ID as VarInt
        buf.write_var_int(self.dimension_id);

        // Write sub-chunk count as unsigned VarInt
        buf.write_unsigned_var_int(self.sub_chunk_count);

        // Write cache enabled flag
        buf.put_u8(if self.cache_enabled { 1 } else { 0 });

        // If caching is enabled, write blob hashes
        if self.cache_enabled {
            buf.write_unsigned_var_int(self.cache_blobs.len() as u32);
            for &blob in &self.cache_blobs {
                buf.put_u64_le(blob);
            }
        }

        // Write raw chunk data length and data
        buf.write_unsigned_var_int(self.data.len() as u32);
        buf.extend_from_slice(&self.data);

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read chunk position
        let chunk_x = buf.read_var_int()?;
        let chunk_z = buf.read_var_int()?;

        // Read dimension ID
        let dimension_id = buf.read_var_int()?;

        // Read sub-chunk count
        let sub_chunk_count = buf.read_unsigned_var_int()?;

        // Read cache enabled flag
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let cache_enabled = buf.get_u8() != 0;

        // Read cache blobs if enabled
        let cache_blobs = if cache_enabled {
            let count = buf.read_unsigned_var_int()? as usize;
            let mut blobs = Vec::with_capacity(count);
            for _ in 0..count {
                if buf.remaining() < 8 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                blobs.push(buf.get_u64_le());
            }
            blobs
        } else {
            Vec::new()
        };

        // Read chunk data
        let data_len = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < data_len {
            return Err(ProtocolError::BufferUnderflow);
        }
        let data = buf.copy_to_bytes(data_len).to_vec();

        Ok(Self {
            chunk_x,
            chunk_z,
            dimension_id,
            sub_chunk_count,
            cache_enabled,
            cache_blobs,
            data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let packet = LevelChunkPacket::new(10, -5, 0, 16, vec![1, 2, 3, 4, 5]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelChunkPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.chunk_x, 10);
        assert_eq!(decoded.chunk_z, -5);
        assert_eq!(decoded.dimension_id, 0);
        assert_eq!(decoded.sub_chunk_count, 16);
        assert!(!decoded.cache_enabled);
        assert!(decoded.cache_blobs.is_empty());
        assert_eq!(decoded.data, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn test_roundtrip_with_cache() {
        let packet = LevelChunkPacket::with_cache(
            100,
            200,
            1,
            24,
            vec![0xDEADBEEF, 0xCAFEBABE],
            vec![0xFF; 100],
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelChunkPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.chunk_x, 100);
        assert_eq!(decoded.chunk_z, 200);
        assert_eq!(decoded.dimension_id, 1);
        assert_eq!(decoded.sub_chunk_count, 24);
        assert!(decoded.cache_enabled);
        assert_eq!(decoded.cache_blobs, vec![0xDEADBEEF, 0xCAFEBABE]);
        assert_eq!(decoded.data.len(), 100);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(LevelChunkPacket::PACKET_ID, 58);
        assert_eq!(LevelChunkPacket::packet_id(), 58);
    }

    #[test]
    fn test_negative_coordinates() {
        let packet = LevelChunkPacket::new(-1000, -2000, 2, 8, vec![]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelChunkPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.chunk_x, -1000);
        assert_eq!(decoded.chunk_z, -2000);
        assert_eq!(decoded.dimension_id, 2);
    }
}
