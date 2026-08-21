//! Sub chunk request packet
//!
//! Client request for sub chunk data.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SubChunkRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SubChunkRequestPacket.java
//!
//! Packet ID: 175 (since v471)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::network_chunk_publisher_update::BlockPos;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Sub chunk position offset (byte coordinates)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SubChunkOffset {
    pub x: i8,
    pub y: i8,
    pub z: i8,
}

impl SubChunkOffset {
    pub fn new(x: i8, y: i8, z: i8) -> Self {
        Self { x, y, z }
    }
}

/// Packet ID: 175
///
/// Client request for sub chunk data from the server.
/// In v486+, supports requesting multiple sub chunks via offsets.
///
/// @since v471
/// Position offsets added in v486
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SubChunkRequestPacket.java
#[derive(Debug, Clone, Default)]
pub struct SubChunkRequestPacket {
    /// Dimension ID
    pub dimension: i32,

    /// Base sub chunk position (VarInt coordinates)
    pub sub_chunk_position: BlockPos,

    /// Additional position offsets (v486+)
    /// Each offset is relative to sub_chunk_position
    pub position_offsets: Vec<SubChunkOffset>,
}

impl BedrockPacket for SubChunkRequestPacket {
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

impl VersionedPacket for SubChunkRequestPacket {
    fn packet_id() -> u32 {
        175
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.dimension);

        // `SubChunkRequestSerializer_v1001` changes both ordering and the base
        // position encoding: offsets precede a fixed-width LE Vector3i.
        if version >= 1001 {
            buf.write_unsigned_var_int(self.position_offsets.len() as u32);
            for offset in &self.position_offsets {
                buf.put_i8(offset.x);
                buf.put_i8(offset.y);
                buf.put_i8(offset.z);
            }
            buf.put_i32_le(self.sub_chunk_position.x);
            buf.put_i32_le(self.sub_chunk_position.y);
            buf.put_i32_le(self.sub_chunk_position.z);
            return Ok(());
        }

        // Write sub chunk position using VarInt
        buf.write_var_int(self.sub_chunk_position.x);
        buf.write_var_int(self.sub_chunk_position.y);
        buf.write_var_int(self.sub_chunk_position.z);

        // v486+ adds position offsets array
        if version >= 486 {
            buf.put_u32_le(self.position_offsets.len() as u32);
            for offset in &self.position_offsets {
                buf.put_i8(offset.x);
                buf.put_i8(offset.y);
                buf.put_i8(offset.z);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let dimension = buf.read_var_int()?;

        if version >= 1001 {
            let count = buf.read_unsigned_var_int()? as usize;
            if count > 8192 || buf.remaining() < count * 3 + 12 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let mut position_offsets = Vec::with_capacity(count);
            for _ in 0..count {
                position_offsets.push(SubChunkOffset {
                    x: buf.get_i8(),
                    y: buf.get_i8(),
                    z: buf.get_i8(),
                });
            }
            let sub_chunk_position = BlockPos {
                x: buf.get_i32_le(),
                y: buf.get_i32_le(),
                z: buf.get_i32_le(),
            };
            return Ok(Self {
                dimension,
                sub_chunk_position,
                position_offsets,
            });
        }

        let x = buf.read_var_int()?;
        let y = buf.read_var_int()?;
        let z = buf.read_var_int()?;
        let sub_chunk_position = BlockPos { x, y, z };

        let position_offsets = if version >= 486 {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let count = buf.get_u32_le() as usize;
            // Limit to prevent OOM (based on CloudburstMC's MAX_SUB_CHUNKS)
            let count = count.min(138240);

            if buf.remaining() < count * 3 {
                return Err(ProtocolError::BufferUnderflow);
            }

            let mut offsets = Vec::with_capacity(count);
            for _ in 0..count {
                offsets.push(SubChunkOffset {
                    x: buf.get_i8(),
                    y: buf.get_i8(),
                    z: buf.get_i8(),
                });
            }
            offsets
        } else {
            Vec::new()
        };

        Ok(Self {
            dimension,
            sub_chunk_position,
            position_offsets,
        })
    }
}

impl SubChunkRequestPacket {
    /// Create a new sub chunk request for a single position
    pub fn new(dimension: i32, position: BlockPos) -> Self {
        Self {
            dimension,
            sub_chunk_position: position,
            position_offsets: Vec::new(),
        }
    }

    /// Create a sub chunk request with multiple offsets
    pub fn with_offsets(dimension: i32, position: BlockPos, offsets: Vec<SubChunkOffset>) -> Self {
        Self {
            dimension,
            sub_chunk_position: position,
            position_offsets: offsets,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sub_chunk_request_v471_roundtrip() {
        let original = SubChunkRequestPacket::new(0, BlockPos { x: 10, y: 4, z: -5 });

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 471).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SubChunkRequestPacket::deserialize(&mut read_buf, 471).unwrap();

        assert_eq!(decoded.dimension, 0);
        assert_eq!(decoded.sub_chunk_position.x, 10);
        assert_eq!(decoded.sub_chunk_position.y, 4);
        assert_eq!(decoded.sub_chunk_position.z, -5);
        assert!(decoded.position_offsets.is_empty());
    }

    #[test]
    fn test_sub_chunk_request_v486_roundtrip() {
        let original = SubChunkRequestPacket::with_offsets(
            1,
            BlockPos { x: 0, y: 0, z: 0 },
            vec![
                SubChunkOffset::new(0, 0, 0),
                SubChunkOffset::new(1, 0, 0),
                SubChunkOffset::new(0, 1, 0),
                SubChunkOffset::new(-1, -1, -1),
            ],
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 486).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SubChunkRequestPacket::deserialize(&mut read_buf, 486).unwrap();

        assert_eq!(decoded.dimension, 1);
        assert_eq!(decoded.position_offsets.len(), 4);
        assert_eq!(decoded.position_offsets[3].x, -1);
        assert_eq!(decoded.position_offsets[3].y, -1);
        assert_eq!(decoded.position_offsets[3].z, -1);
    }

    #[test]
    fn test_sub_chunk_request_v1001_fixed_position_after_offsets() {
        let original = SubChunkRequestPacket::with_offsets(
            -1,
            BlockPos {
                x: 12,
                y: -4,
                z: 98,
            },
            vec![SubChunkOffset::new(1, 2, 3)],
        );
        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 1001).unwrap();
        let decoded = SubChunkRequestPacket::deserialize(&mut buf.freeze(), 1001).unwrap();
        assert_eq!(decoded.dimension, -1);
        assert_eq!(decoded.sub_chunk_position.x, 12);
        assert_eq!(decoded.sub_chunk_position.y, -4);
        assert_eq!(decoded.sub_chunk_position.z, 98);
        assert_eq!(decoded.position_offsets, vec![SubChunkOffset::new(1, 2, 3)]);
    }
}
