//! Sub-chunk packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SubChunkPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SubChunkPacket.java
//!
//! Serializers:
//! - v471: org/cloudburstmc/protocol/bedrock/codec/v471/serializer/SubChunkSerializer_v471.java
//! - v475: org/cloudburstmc/protocol/bedrock/codec/v475/serializer/SubChunkSerializer_v475.java
//! - v486: org/cloudburstmc/protocol/bedrock/codec/v486/serializer/SubChunkSerializer_v486.java
//! - v818: org/cloudburstmc/protocol/bedrock/codec/v818/serializer/SubChunkSerializer_v818.java
//!
//! Packet ID: 174
//!
//! Tier 2 packet: Complex version-dependent format changes and conditional serialization.
//!
//! Version History:
//! - v471: Single sub-chunk format (dimension, position, data, result, heightmap)
//! - v475: Adds cache support (cacheEnabled at end, blobId if enabled)
//! - v486: Multi-sub-chunk format with center position, sub-chunk offsets
//! - v818: Adds render height map data

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::network_chunk_publisher_update::BlockPos;
use crate::packet::sub_chunk_request::SubChunkOffset;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Height map data length (16x16 = 256)
const HEIGHT_MAP_LENGTH: usize = 256;

/// Result of a sub-chunk request
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/SubChunkRequestResult.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum SubChunkRequestResult {
    #[default]
    Undefined = 0,
    Success = 1,
    ChunkNotFound = 2,
    InvalidDimension = 3,
    PlayerNotFound = 4,
    IndexOutOfBounds = 5,
    SuccessAllAir = 6,
}

impl SubChunkRequestResult {
    pub fn from_ordinal(value: u32) -> Self {
        match value {
            0 => Self::Undefined,
            1 => Self::Success,
            2 => Self::ChunkNotFound,
            3 => Self::InvalidDimension,
            4 => Self::PlayerNotFound,
            5 => Self::IndexOutOfBounds,
            6 => Self::SuccessAllAir,
            _ => Self::Undefined,
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Height map data type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/HeightMapDataType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum HeightMapDataType {
    #[default]
    NoData = 0,
    HasData = 1,
    TooHigh = 2,
    TooLow = 3,
    Copied = 4,
}

impl HeightMapDataType {
    pub fn from_ordinal(value: u8) -> Self {
        match value {
            0 => Self::NoData,
            1 => Self::HasData,
            2 => Self::TooHigh,
            3 => Self::TooLow,
            4 => Self::Copied,
            _ => Self::NoData,
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Sub-chunk data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/SubChunkData.java
#[derive(Debug, Clone, Default)]
pub struct SubChunkData {
    /// Position (absolute in v471-v475, offset from center in v486+)
    pub position: SubChunkOffset,
    /// Chunk data bytes
    pub data: Vec<u8>,
    /// Request result
    pub result: SubChunkRequestResult,
    /// Height map data type
    pub height_map_type: HeightMapDataType,
    /// Height map data (256 bytes when type is HasData)
    pub height_map_data: Vec<u8>,
    /// Render height map type (v818+)
    pub render_height_map_type: HeightMapDataType,
    /// Render height map data (v818+)
    pub render_height_map_data: Vec<u8>,
    /// Cache blob ID. Pre-v2168 presence is driven by the packet-level `cache_enabled` flag
    /// (see `SubChunkSerializer_v818`); v2168 makes it a genuine per-subchunk nullable field
    /// (`SubChunkData.blobId` is `@Nullable Long` in Java) with its own bool-prefixed optional
    /// on the wire (`SubChunkSerializer_v2168`).
    pub blob_id: Option<u64>,
}

/// Packet ID: 174
///
/// Sent to provide sub-chunk data to the client.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SubChunkPacket.java
#[derive(Debug, Clone, Default)]
pub struct SubChunkPacket {
    /// Dimension ID
    pub dimension: i32,
    /// Whether blob caching is enabled
    pub cache_enabled: bool,
    /// Center position (v486+). This is an absolute chunk-section coordinate (Java's
    /// `Vector3i centerPosition`, full `i32` range), not a small relative offset - unlike
    /// [`SubChunkData::position`], which genuinely is byte-ranged.
    pub center_position: BlockPos,
    /// Sub-chunk data list
    pub sub_chunks: Vec<SubChunkData>,
}

impl SubChunkPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 174;

    /// Create a new empty SubChunkPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a SubChunkPacket with dimension and sub-chunks
    pub fn with_data(dimension: i32, sub_chunks: Vec<SubChunkData>) -> Self {
        Self {
            dimension,
            cache_enabled: false,
            center_position: BlockPos::default(),
            sub_chunks,
        }
    }
}

impl BedrockPacket for SubChunkPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // SubChunk not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for SubChunkPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 486 {
            // v486+: Multi-sub-chunk format
            self.serialize_v486(buf, version)
        } else if version >= 475 {
            // v475: Single sub-chunk with cache at end
            self.serialize_v475(buf, version)
        } else {
            // v471: Original single sub-chunk format
            self.serialize_v471(buf)
        }
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 486 {
            Self::deserialize_v486(buf, version)
        } else if version >= 475 {
            Self::deserialize_v475(buf)
        } else {
            Self::deserialize_v471(buf)
        }
    }
}

impl SubChunkPacket {
    // ========== v471 Serialization ==========

    fn serialize_v471(&self, buf: &mut BytesMut) -> Result<(), ProtocolError> {
        buf.write_var_int(self.dimension);

        if let Some(sub_chunk) = self.sub_chunks.first() {
            // Position as Vector3i (signed varints)
            buf.write_var_int(sub_chunk.position.x as i32);
            buf.write_unsigned_var_int(sub_chunk.position.y as u32);
            buf.write_var_int(sub_chunk.position.z as i32);

            // Data with length prefix
            buf.write_unsigned_var_int(sub_chunk.data.len() as u32);
            buf.extend_from_slice(&sub_chunk.data);

            // Result as VarInt
            buf.write_var_int(sub_chunk.result.ordinal() as i32);

            // Height map type
            buf.write_u8(sub_chunk.height_map_type.ordinal());

            // Height map data (always 256 bytes in v471)
            if sub_chunk.height_map_data.len() >= HEIGHT_MAP_LENGTH {
                buf.extend_from_slice(&sub_chunk.height_map_data[..HEIGHT_MAP_LENGTH]);
            } else {
                buf.extend_from_slice(&sub_chunk.height_map_data);
                // Pad with zeros
                for _ in sub_chunk.height_map_data.len()..HEIGHT_MAP_LENGTH {
                    buf.write_u8(0);
                }
            }
        }

        Ok(())
    }

    fn deserialize_v471(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let dimension = buf.read_var_int()?;

        // Position as Vector3i
        let x = buf.read_var_int()? as i8;
        let y = buf.read_unsigned_var_int()? as i8;
        let z = buf.read_var_int()? as i8;

        // Data
        let data_len = buf.read_unsigned_var_int()? as usize;
        if buf.len() < data_len {
            return Err(ProtocolError::DeserializeError("Not enough data for sub-chunk".into()));
        }
        let data = buf.split_to(data_len).to_vec();

        // Result
        let result = SubChunkRequestResult::from_ordinal(buf.read_var_int()? as u32);

        // Height map
        let height_map_type = HeightMapDataType::from_ordinal(buf.read_u8()?);
        if buf.len() < HEIGHT_MAP_LENGTH {
            return Err(ProtocolError::DeserializeError("Not enough data for height map".into()));
        }
        let height_map_data = buf.split_to(HEIGHT_MAP_LENGTH).to_vec();

        Ok(Self {
            dimension,
            cache_enabled: false,
            center_position: BlockPos::default(),
            sub_chunks: vec![SubChunkData {
                position: SubChunkOffset::new(x, y, z),
                data,
                result,
                height_map_type,
                height_map_data,
                render_height_map_type: HeightMapDataType::NoData,
                render_height_map_data: Vec::new(),
                blob_id: None,
            }],
        })
    }

    // ========== v475 Serialization ==========

    // Version parameter unused: v475 format is consistent within this serializer
    fn serialize_v475(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.dimension);

        if let Some(sub_chunk) = self.sub_chunks.first() {
            // Position as Vector3i
            buf.write_var_int(sub_chunk.position.x as i32);
            buf.write_unsigned_var_int(sub_chunk.position.y as u32);
            buf.write_var_int(sub_chunk.position.z as i32);

            // Data
            buf.write_unsigned_var_int(sub_chunk.data.len() as u32);
            buf.extend_from_slice(&sub_chunk.data);

            // Result
            buf.write_var_int(sub_chunk.result.ordinal() as i32);

            // Height map
            buf.write_u8(sub_chunk.height_map_type.ordinal());
            if sub_chunk.height_map_type == HeightMapDataType::HasData {
                Self::write_height_map(buf, &sub_chunk.height_map_data);
            }
        }

        // Cache at end (v475)
        buf.write_bool(self.cache_enabled);
        if self.cache_enabled {
            if let Some(sub_chunk) = self.sub_chunks.first() {
                buf.write_i64_le(sub_chunk.blob_id.unwrap_or(0) as i64);
            } else {
                buf.write_i64_le(0);
            }
        }

        Ok(())
    }

    fn deserialize_v475(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let dimension = buf.read_var_int()?;

        // Position
        let x = buf.read_var_int()? as i8;
        let y = buf.read_unsigned_var_int()? as i8;
        let z = buf.read_var_int()? as i8;

        // Data
        let data_len = buf.read_unsigned_var_int()? as usize;
        if buf.len() < data_len {
            return Err(ProtocolError::DeserializeError("Not enough data for sub-chunk".into()));
        }
        let data = buf.split_to(data_len).to_vec();

        // Result
        let result = SubChunkRequestResult::from_ordinal(buf.read_var_int()? as u32);

        // Height map
        let height_map_type = HeightMapDataType::from_ordinal(buf.read_u8()?);
        let height_map_data = if height_map_type == HeightMapDataType::HasData {
            Self::read_height_map(buf)?
        } else {
            Vec::new()
        };

        // Cache
        let cache_enabled = buf.read_bool()?;
        let blob_id = if cache_enabled {
            Some(buf.read_i64_le()? as u64)
        } else {
            None
        };

        Ok(Self {
            dimension,
            cache_enabled,
            center_position: BlockPos::default(),
            sub_chunks: vec![SubChunkData {
                position: SubChunkOffset::new(x, y, z),
                data,
                result,
                height_map_type,
                height_map_data,
                render_height_map_type: HeightMapDataType::NoData,
                render_height_map_data: Vec::new(),
                blob_id,
            }],
        })
    }

    // ========== v486+ Serialization ==========

    fn serialize_v486(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Cache at start in v486+
        buf.write_bool(self.cache_enabled);
        buf.write_var_int(self.dimension);

        // Center position: a real (possibly world-scale) chunk-section coordinate, not a
        // byte-ranged offset. v2168 switches from VarInt-encoded to fixed-width LE i32
        // (`SubChunkSerializer_v2168.serialize`).
        if version >= 2168 {
            buf.put_i32_le(self.center_position.x);
            buf.put_i32_le(self.center_position.y);
            buf.put_i32_le(self.center_position.z);
        } else {
            buf.write_var_int(self.center_position.x);
            buf.write_unsigned_var_int(self.center_position.y as u32);
            buf.write_var_int(self.center_position.z);
        }

        // Sub-chunk count: fixed i32 LE pre-v2168, unsigned VarInt at v2168+
        // (`BedrockCodecHelper.writeArray`'s default length writer).
        if version >= 2168 {
            buf.write_unsigned_var_int(self.sub_chunks.len() as u32);
        } else {
            buf.put_i32_le(self.sub_chunks.len() as i32);
        }

        // Each sub-chunk
        for sub_chunk in &self.sub_chunks {
            self.serialize_sub_chunk_v486(buf, sub_chunk, version)?;
        }

        Ok(())
    }

    fn serialize_sub_chunk_v486(&self, buf: &mut BytesMut, sub_chunk: &SubChunkData, version: i32) -> Result<(), ProtocolError> {
        // Offset as 3 signed bytes
        buf.write_i8(sub_chunk.position.x);
        buf.write_i8(sub_chunk.position.y);
        buf.write_i8(sub_chunk.position.z);

        // Result as byte
        buf.write_u8(sub_chunk.result.ordinal());

        if version >= 2168 {
            // v2168 replaces the result/cache-driven conditional with an explicit
            // bool-prefixed optional (`helper.writeOptionalNull`, presence = data != null).
            // A non-empty `data` Vec is this crate's stand-in for "present".
            let has_data = !sub_chunk.data.is_empty();
            buf.write_bool(has_data);
            if has_data {
                buf.write_unsigned_var_int(sub_chunk.data.len() as u32);
                buf.extend_from_slice(&sub_chunk.data);
            }
        } else if sub_chunk.result != SubChunkRequestResult::SuccessAllAir || !self.cache_enabled {
            buf.write_unsigned_var_int(sub_chunk.data.len() as u32);
            buf.extend_from_slice(&sub_chunk.data);
        }

        // Height map
        buf.write_u8(sub_chunk.height_map_type.ordinal());
        if version >= 2168 {
            // v2168 adds an explicit presence bool alongside the type byte
            // (`helper.writeOptional`, predicate `heightMapData != null`).
            let has_height_map = sub_chunk.height_map_type == HeightMapDataType::HasData;
            buf.write_bool(has_height_map);
            if has_height_map {
                Self::write_height_map(buf, &sub_chunk.height_map_data);
            }
        } else if sub_chunk.height_map_type == HeightMapDataType::HasData {
            Self::write_height_map(buf, &sub_chunk.height_map_data);
        }

        // v818+: Render height map
        if version >= 818 {
            buf.write_u8(sub_chunk.render_height_map_type.ordinal());
            if version >= 2168 {
                let has_render_height_map =
                    sub_chunk.render_height_map_type == HeightMapDataType::HasData;
                buf.write_bool(has_render_height_map);
                if has_render_height_map {
                    Self::write_height_map(buf, &sub_chunk.render_height_map_data);
                }
            } else if sub_chunk.render_height_map_type == HeightMapDataType::HasData {
                Self::write_height_map(buf, &sub_chunk.render_height_map_data);
            }
        }

        if version >= 2168 {
            // v2168 makes blobId a genuine per-subchunk nullable field
            // (`helper.writeOptionalNull`, predicate `Objects::nonNull`), independent of the
            // packet-level `cache_enabled` flag used pre-v2168.
            buf.write_bool(sub_chunk.blob_id.is_some());
            if let Some(blob_id) = sub_chunk.blob_id {
                buf.write_i64_le(blob_id as i64);
            }
        } else if self.cache_enabled {
            buf.write_i64_le(sub_chunk.blob_id.unwrap_or(0) as i64);
        }

        Ok(())
    }

    fn deserialize_v486(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let cache_enabled = buf.read_bool()?;
        let dimension = buf.read_var_int()?;

        let center_position = if version >= 2168 {
            if buf.remaining() < 12 {
                return Err(ProtocolError::BufferUnderflow);
            }
            BlockPos {
                x: buf.get_i32_le(),
                y: buf.get_i32_le(),
                z: buf.get_i32_le(),
            }
        } else {
            BlockPos {
                x: buf.read_var_int()?,
                y: buf.read_unsigned_var_int()? as i32,
                z: buf.read_var_int()?,
            }
        };

        // Sub-chunk count
        let count = if version >= 2168 {
            buf.read_unsigned_var_int()? as usize
        } else {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_i32_le() as usize
        };
        let mut sub_chunks = Vec::with_capacity(count.min(4096));

        for _ in 0..count {
            let sub_chunk = Self::deserialize_sub_chunk_v486(buf, cache_enabled, version)?;
            sub_chunks.push(sub_chunk);
        }

        Ok(Self {
            dimension,
            cache_enabled,
            center_position,
            sub_chunks,
        })
    }

    fn deserialize_sub_chunk_v486(buf: &mut Bytes, cache_enabled: bool, version: i32) -> Result<SubChunkData, ProtocolError> {
        // Offset
        let x = buf.read_i8()?;
        let y = buf.read_i8()?;
        let z = buf.read_i8()?;

        // Result
        let result = SubChunkRequestResult::from_ordinal(buf.read_u8()? as u32);

        // Data
        let data = if version >= 2168 {
            if buf.read_bool()? {
                let data_len = buf.read_unsigned_var_int()? as usize;
                if buf.len() < data_len {
                    return Err(ProtocolError::DeserializeError("Not enough data for sub-chunk".into()));
                }
                buf.split_to(data_len).to_vec()
            } else {
                Vec::new()
            }
        } else if result != SubChunkRequestResult::SuccessAllAir || !cache_enabled {
            let data_len = buf.read_unsigned_var_int()? as usize;
            if buf.len() < data_len {
                return Err(ProtocolError::DeserializeError("Not enough data for sub-chunk".into()));
            }
            buf.split_to(data_len).to_vec()
        } else {
            Vec::new()
        };

        // Height map
        let height_map_type = HeightMapDataType::from_ordinal(buf.read_u8()?);
        let height_map_data = if version >= 2168 {
            if buf.read_bool()? {
                Self::read_height_map(buf)?
            } else {
                Vec::new()
            }
        } else if height_map_type == HeightMapDataType::HasData {
            Self::read_height_map(buf)?
        } else {
            Vec::new()
        };

        // v818+: Render height map
        let (render_height_map_type, render_height_map_data) = if version >= 818 {
            let render_type = HeightMapDataType::from_ordinal(buf.read_u8()?);
            let render_data = if version >= 2168 {
                if buf.read_bool()? {
                    Self::read_height_map(buf)?
                } else {
                    Vec::new()
                }
            } else if render_type == HeightMapDataType::HasData {
                Self::read_height_map(buf)?
            } else {
                Vec::new()
            };
            (render_type, render_data)
        } else {
            (HeightMapDataType::NoData, Vec::new())
        };

        // Blob ID
        let blob_id = if version >= 2168 {
            if buf.read_bool()? {
                Some(buf.read_i64_le()? as u64)
            } else {
                None
            }
        } else if cache_enabled {
            Some(buf.read_i64_le()? as u64)
        } else {
            None
        };

        Ok(SubChunkData {
            position: SubChunkOffset::new(x, y, z),
            data,
            result,
            height_map_type,
            height_map_data,
            render_height_map_type,
            render_height_map_data,
            blob_id,
        })
    }

    // ========== Helpers ==========

    fn write_height_map(buf: &mut BytesMut, data: &[u8]) {
        if data.len() >= HEIGHT_MAP_LENGTH {
            buf.extend_from_slice(&data[..HEIGHT_MAP_LENGTH]);
        } else {
            buf.extend_from_slice(data);
            // Pad with zeros
            for _ in data.len()..HEIGHT_MAP_LENGTH {
                buf.write_u8(0);
            }
        }
    }

    fn read_height_map(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
        if buf.len() < HEIGHT_MAP_LENGTH {
            return Err(ProtocolError::DeserializeError("Not enough data for height map".into()));
        }
        Ok(buf.split_to(HEIGHT_MAP_LENGTH).to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sub_chunk_request_result() {
        assert_eq!(SubChunkRequestResult::from_ordinal(0), SubChunkRequestResult::Undefined);
        assert_eq!(SubChunkRequestResult::from_ordinal(1), SubChunkRequestResult::Success);
        assert_eq!(SubChunkRequestResult::from_ordinal(6), SubChunkRequestResult::SuccessAllAir);
        assert_eq!(SubChunkRequestResult::Success.ordinal(), 1);
    }

    #[test]
    fn test_height_map_data_type() {
        assert_eq!(HeightMapDataType::from_ordinal(0), HeightMapDataType::NoData);
        assert_eq!(HeightMapDataType::from_ordinal(1), HeightMapDataType::HasData);
        assert_eq!(HeightMapDataType::HasData.ordinal(), 1);
    }

    #[test]
    fn test_roundtrip_v471() {
        let packet = SubChunkPacket {
            dimension: 0,
            cache_enabled: false,
            center_position: BlockPos::default(),
            sub_chunks: vec![SubChunkData {
                position: SubChunkOffset::new(1, 2, 3),
                data: vec![0x01, 0x02, 0x03, 0x04],
                result: SubChunkRequestResult::Success,
                height_map_type: HeightMapDataType::HasData,
                height_map_data: vec![0u8; HEIGHT_MAP_LENGTH],
                render_height_map_type: HeightMapDataType::NoData,
                render_height_map_data: Vec::new(),
                blob_id: None,
            }],
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 471).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SubChunkPacket::deserialize(&mut read_buf, 471).unwrap();

        assert_eq!(decoded.dimension, 0);
        assert_eq!(decoded.sub_chunks.len(), 1);
        assert_eq!(decoded.sub_chunks[0].position.x, 1);
        assert_eq!(decoded.sub_chunks[0].result, SubChunkRequestResult::Success);
    }

    #[test]
    fn test_roundtrip_v475() {
        let packet = SubChunkPacket {
            dimension: 1,
            cache_enabled: true,
            center_position: BlockPos::default(),
            sub_chunks: vec![SubChunkData {
                position: SubChunkOffset::new(5, 10, -3),
                data: vec![0xAA, 0xBB],
                result: SubChunkRequestResult::Success,
                height_map_type: HeightMapDataType::HasData,
                height_map_data: vec![42u8; HEIGHT_MAP_LENGTH],
                render_height_map_type: HeightMapDataType::NoData,
                render_height_map_data: Vec::new(),
                blob_id: Some(123456789),
            }],
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 475).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SubChunkPacket::deserialize(&mut read_buf, 475).unwrap();

        assert_eq!(decoded.dimension, 1);
        assert!(decoded.cache_enabled);
        assert_eq!(decoded.sub_chunks[0].blob_id, Some(123456789));
    }

    #[test]
    fn test_roundtrip_v486() {
        let packet = SubChunkPacket {
            dimension: 2,
            cache_enabled: false,
            center_position: BlockPos::new(10, 20, 30),
            sub_chunks: vec![
                SubChunkData {
                    position: SubChunkOffset::new(0, 0, 0),
                    data: vec![0x11, 0x22],
                    result: SubChunkRequestResult::Success,
                    height_map_type: HeightMapDataType::NoData,
                    height_map_data: Vec::new(),
                    render_height_map_type: HeightMapDataType::NoData,
                    render_height_map_data: Vec::new(),
                    blob_id: None,
                },
                SubChunkData {
                    position: SubChunkOffset::new(1, 0, 0),
                    data: vec![0x33, 0x44],
                    result: SubChunkRequestResult::Success,
                    height_map_type: HeightMapDataType::HasData,
                    height_map_data: vec![1u8; HEIGHT_MAP_LENGTH],
                    render_height_map_type: HeightMapDataType::NoData,
                    render_height_map_data: Vec::new(),
                    blob_id: None,
                },
            ],
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 486).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SubChunkPacket::deserialize(&mut read_buf, 486).unwrap();

        assert_eq!(decoded.dimension, 2);
        assert_eq!(decoded.center_position.x, 10);
        assert_eq!(decoded.sub_chunks.len(), 2);
        assert_eq!(decoded.sub_chunks[1].height_map_type, HeightMapDataType::HasData);
    }

    #[test]
    fn test_roundtrip_v818_with_render_heightmap() {
        let packet = SubChunkPacket {
            dimension: 0,
            cache_enabled: true,
            center_position: BlockPos::new(0, 5, 0),
            sub_chunks: vec![SubChunkData {
                position: SubChunkOffset::new(0, 0, 0),
                data: vec![0xFF],
                result: SubChunkRequestResult::Success,
                height_map_type: HeightMapDataType::HasData,
                height_map_data: vec![10u8; HEIGHT_MAP_LENGTH],
                render_height_map_type: HeightMapDataType::HasData,
                render_height_map_data: vec![20u8; HEIGHT_MAP_LENGTH],
                blob_id: Some(999),
            }],
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 818).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SubChunkPacket::deserialize(&mut read_buf, 818).unwrap();

        assert!(decoded.cache_enabled);
        assert_eq!(decoded.sub_chunks[0].render_height_map_type, HeightMapDataType::HasData);
        assert_eq!(decoded.sub_chunks[0].render_height_map_data.len(), HEIGHT_MAP_LENGTH);
        assert_eq!(decoded.sub_chunks[0].blob_id, Some(999));
    }

    #[test]
    fn test_all_air_with_cache() {
        let packet = SubChunkPacket {
            dimension: 0,
            cache_enabled: true,
            center_position: BlockPos::new(0, 0, 0),
            sub_chunks: vec![SubChunkData {
                position: SubChunkOffset::new(0, 0, 0),
                data: Vec::new(), // No data for all-air with cache
                result: SubChunkRequestResult::SuccessAllAir,
                height_map_type: HeightMapDataType::NoData,
                height_map_data: Vec::new(),
                render_height_map_type: HeightMapDataType::NoData,
                render_height_map_data: Vec::new(),
                blob_id: Some(12345),
            }],
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 486).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SubChunkPacket::deserialize(&mut read_buf, 486).unwrap();

        assert_eq!(decoded.sub_chunks[0].result, SubChunkRequestResult::SuccessAllAir);
        assert!(decoded.sub_chunks[0].data.is_empty());
        assert_eq!(decoded.sub_chunks[0].blob_id, Some(12345));
    }

    #[test]
    fn test_roundtrip_v2168_center_position_full_i32() {
        // v2168 writes center position as fixed-width LE i32, and the pre-2168 VarInt scheme
        // must also carry the full range now that `center_position` is no longer truncated to
        // `SubChunkOffset`'s i8. Use a coordinate outside i8 range (-128..127) to prove it.
        let packet = SubChunkPacket {
            dimension: 0,
            cache_enabled: false,
            center_position: BlockPos::new(50_000, -30_000, 12_345),
            sub_chunks: vec![],
        };

        for version in [486, 2168] {
            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, version).unwrap();
            let mut read_buf = buf.freeze();
            let decoded = SubChunkPacket::deserialize(&mut read_buf, version).unwrap();
            assert!(read_buf.is_empty(), "no trailing bytes at version {version}");
            assert_eq!(decoded.center_position, BlockPos::new(50_000, -30_000, 12_345));
        }
    }

    #[test]
    fn test_roundtrip_v2168_subchunk_data_and_blob_id_are_independent_optionals() {
        let packet = SubChunkPacket {
            dimension: 3,
            cache_enabled: false,
            center_position: BlockPos::new(1, 2, 3),
            sub_chunks: vec![
                SubChunkData {
                    position: SubChunkOffset::new(0, 0, 0),
                    data: vec![0xAA, 0xBB, 0xCC],
                    result: SubChunkRequestResult::Success,
                    height_map_type: HeightMapDataType::HasData,
                    height_map_data: vec![7u8; HEIGHT_MAP_LENGTH],
                    render_height_map_type: HeightMapDataType::HasData,
                    render_height_map_data: vec![8u8; HEIGHT_MAP_LENGTH],
                    blob_id: Some(42),
                },
                SubChunkData {
                    position: SubChunkOffset::new(1, 0, 0),
                    data: Vec::new(),
                    result: SubChunkRequestResult::SuccessAllAir,
                    height_map_type: HeightMapDataType::NoData,
                    height_map_data: Vec::new(),
                    render_height_map_type: HeightMapDataType::NoData,
                    render_height_map_data: Vec::new(),
                    blob_id: None,
                },
            ],
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = SubChunkPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.sub_chunks.len(), 2);
        assert_eq!(decoded.sub_chunks[0].data, vec![0xAA, 0xBB, 0xCC]);
        assert_eq!(decoded.sub_chunks[0].blob_id, Some(42));
        assert_eq!(decoded.sub_chunks[0].render_height_map_data.len(), HEIGHT_MAP_LENGTH);
        assert!(decoded.sub_chunks[1].data.is_empty());
        assert_eq!(decoded.sub_chunks[1].blob_id, None);
    }
}
