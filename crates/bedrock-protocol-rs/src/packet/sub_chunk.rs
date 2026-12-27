//! The sections of chunks that the client asked for
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SubChunkPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SubChunkPacket.java

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::sub_chunk_request::SubChunkOffset;
use super::VersionedPacket;
use crate::types::{ProtocolError, ProtocolResult};
use crate::wire::prelude::*;
use crate::wire::{check_len, limits, need, read_entries, ByteArray, Codec, OptSince, U32Le, VarUint, U8};

wire_enum! {
    pub enum SubChunkRequestResult {
        Undefined = 0,
        Success = 1,
        ChunkNotFound = 2,
        InvalidDimension = 3,
        PlayerNotFound = 4,
        IndexOutOfBounds = 5,
        SuccessAllAir = 6,
    }
}

wire_enum! {
    pub enum HeightMapDataType {
        NoData = 0,
        HasData = 1,
        TooHigh = 2,
        TooLow = 3,
        Copied = 4,
    }
}

/// 16 x 16 heights. Since 2193 every row has its length in front.
struct HeightMap;
impl Codec<Vec<u8>> for HeightMap {
    fn write(value: &Vec<u8>, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        if value.len() != 256 {
            return Err(ProtocolError::SerializeError(format!("a height map has 256 heights, not {}", value.len())));
        }
        for row in value.chunks(16) {
            if version >= 2193 {
                VarUint::write(&16, buf, version)?;
            }
            buf.put_slice(row);
        }
        Ok(())
    }
    fn read(buf: &mut Bytes, version: i32) -> ProtocolResult<Vec<u8>> {
        let mut heights = Vec::with_capacity(256);
        for _ in 0..16 {
            if version >= 2193 && <VarUint as Codec<u32>>::read(buf, version)? != 16 {
                return Err(ProtocolError::DeserializeError("a row of a height map has 16 heights".into()));
            }
            need(buf, 16)?;
            heights.extend_from_slice(&buf.split_to(16));
        }
        Ok(heights)
    }
}

/// The derive is the format since 2168. Before, the type of a height map and the cache decide
/// what is there.
#[derive(Debug, Clone, Default, PartialEq, Wire)]
pub struct SubChunkData {
    /// From the center of the packet
    pub position: SubChunkOffset,
    #[wire(U8)]
    pub result: SubChunkRequestResult,
    #[wire(Opt<ByteArray>)]
    pub data: Option<Vec<u8>>,
    #[wire(U8)]
    pub height_map_type: HeightMapDataType,
    #[wire(Opt<HeightMap>)]
    pub height_map_data: Option<Vec<u8>>,
    #[wire(U8)]
    pub render_height_map_type: HeightMapDataType,
    #[wire(Opt<HeightMap>)]
    pub render_height_map_data: Option<Vec<u8>>,
    pub blob_id: Option<u64>,
}

impl SubChunkData {
    fn write_before_v2168(&self, buf: &mut BytesMut, version: i32, cache: bool) -> ProtocolResult<()> {
        self.position.write(buf, version)?;
        U8::write(&self.result, buf, version)?;
        if self.result != SubChunkRequestResult::SuccessAllAir || !cache {
            OptSince::<2168, ByteArray>::write(&self.data, buf, version)?;
        }
        let maps = [
            (self.height_map_type, &self.height_map_data),
            (self.render_height_map_type, &self.render_height_map_data),
        ];
        for (map_type, map) in maps {
            U8::write(&map_type, buf, version)?;
            if map_type == HeightMapDataType::HasData {
                OptSince::<2168, HeightMap>::write(map, buf, version)?;
            }
        }
        if cache {
            OptSince::<2168>::write(&self.blob_id, buf, version)?;
        }
        Ok(())
    }

    fn read_before_v2168(buf: &mut Bytes, version: i32, cache: bool) -> ProtocolResult<Self> {
        let position = Wire::read(buf, version)?;
        let result = U8::read(buf, version)?;
        let has_data = result != SubChunkRequestResult::SuccessAllAir || !cache;
        let data = has_data.then(|| ByteArray::read(buf, version)).transpose()?;
        let mut height_map = || {
            let map_type = U8::read(buf, version)?;
            let map = (map_type == HeightMapDataType::HasData).then(|| HeightMap::read(buf, version)).transpose()?;
            ProtocolResult::Ok((map_type, map))
        };
        let (height_map_type, height_map_data) = height_map()?;
        let (render_height_map_type, render_height_map_data) = height_map()?;
        let blob_id = cache.then(|| u64::read(buf, version)).transpose()?;
        Ok(Self {
            position,
            result,
            data,
            height_map_type,
            height_map_data,
            render_height_map_type,
            render_height_map_data,
            blob_id,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SubChunkPacket {
    pub dimension: i32,
    pub cache_enabled: bool,
    pub center_position: Vector3i,
    pub sub_chunks: Vec<SubChunkData>,
}

impl SubChunkPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 174;
}

impl VersionedPacket for SubChunkPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        self.cache_enabled.write(buf, version)?;
        self.dimension.write(buf, version)?;
        if version >= 2168 {
            let Vector3i { x, y, z } = self.center_position;
            [x, y, z].iter().for_each(|number| buf.put_i32_le(*number));
            return self.sub_chunks.write(buf, version);
        }
        self.center_position.write(buf, version)?;
        buf.put_u32_le(self.sub_chunks.len() as u32);
        self.sub_chunks.iter().try_for_each(|sub_chunk| sub_chunk.write_before_v2168(buf, version, self.cache_enabled))
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let cache_enabled = Wire::read(buf, version)?;
        let dimension = Wire::read(buf, version)?;
        if version >= 2168 {
            need(buf, 12)?;
            let center_position = Vector3i::new(buf.get_i32_le(), buf.get_i32_le(), buf.get_i32_le());
            return Ok(Self { dimension, cache_enabled, center_position, sub_chunks: Wire::read(buf, version)? });
        }
        let center_position = Wire::read(buf, version)?;
        let len = check_len(<U32Le as Codec<u32>>::read(buf, version)? as usize, limits::CLIENTBOUND_LIST)?;
        let sub_chunks = read_entries(buf, len, |buf| SubChunkData::read_before_v2168(buf, version, cache_enabled))?;
        Ok(Self { dimension, cache_enabled, center_position, sub_chunks })
    }
}
