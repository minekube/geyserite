//! The blocks and biomes of a chunk
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelChunkPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelChunkPacket.java

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolResult, VarIntRead, VarIntWrite};
use crate::wire::{read_entries, Wire};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelChunkPacket {
    pub chunk_x: i32,
    pub chunk_z: i32,
    pub dimension_id: i32,
    /// Before 2168 only written when the client does not request the sub chunks
    pub sub_chunk_count: u32,
    /// Whether the client asks for the sub chunks itself
    pub request_sub_chunks: bool,
    /// How many sub chunks the client may request, all of them if negative
    pub sub_chunk_limit: i32,
    pub cache_enabled: bool,
    pub cache_blobs: Vec<u64>,
    pub data: Vec<u8>,
    /// Since version 2225
    pub client_biome_update: bool,
}

/// Instead of the number of sub chunks before 2168
const REQUEST_ALL: u32 = -1i32 as u32;
const REQUEST_LIMITED: u32 = -2i32 as u32;

impl VersionedPacket for LevelChunkPacket {
    fn packet_id() -> u32 {
        58
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> ProtocolResult<()> {
        buf.write_var_int(self.chunk_x);
        buf.write_var_int(self.chunk_z);
        buf.write_var_int(self.dimension_id);
        if version >= 2168 {
            buf.write_unsigned_var_int(self.sub_chunk_count);
            self.request_sub_chunks.then_some(self.sub_chunk_limit).write(buf, version)?;
        } else if !self.request_sub_chunks {
            buf.write_unsigned_var_int(self.sub_chunk_count);
        } else if self.sub_chunk_limit < 0 {
            buf.write_unsigned_var_int(REQUEST_ALL);
        } else {
            buf.write_unsigned_var_int(REQUEST_LIMITED);
            (self.sub_chunk_limit as u16).write(buf, version)?;
        }
        buf.write_bool(self.cache_enabled);
        if version >= 2168 || self.cache_enabled {
            self.cache_blobs.write(buf, version)?;
        }
        buf.write_byte_array(&self.data);
        if version >= 2225 {
            buf.write_bool(self.client_biome_update);
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> ProtocolResult<Self> {
        let mut packet = Self {
            chunk_x: buf.read_var_int()?,
            chunk_z: buf.read_var_int()?,
            dimension_id: buf.read_var_int()?,
            sub_chunk_count: buf.read_unsigned_var_int()?,
            ..Default::default()
        };
        let limit: Option<i32> = if version >= 2168 {
            Wire::read(buf, version)?
        } else if packet.sub_chunk_count == REQUEST_ALL {
            Some(-1)
        } else if packet.sub_chunk_count == REQUEST_LIMITED {
            Some(u16::read(buf, version)?.into())
        } else {
            None
        };
        if version < 2168 && limit.is_some() {
            packet.sub_chunk_count = 0;
        }
        packet.request_sub_chunks = limit.is_some();
        packet.sub_chunk_limit = limit.unwrap_or(0);
        packet.cache_enabled = buf.read_bool()?;
        if version >= 2168 || packet.cache_enabled {
            let len = buf.read_unsigned_var_int()? as usize;
            packet.cache_blobs = read_entries(buf, len, |buf| Wire::read(buf, version))?;
        }
        packet.data = buf.read_byte_array()?;
        packet.client_biome_update = version >= 2225 && buf.read_bool()?;
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(packet: LevelChunkPacket, version: i32, expected: &[u8]) {
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, version).unwrap();
        assert_eq!(&buf[..], expected, "{version}");
        assert_eq!(LevelChunkPacket::deserialize(&mut buf.freeze(), version).unwrap(), packet);
    }

    #[test]
    fn a_chunk_with_its_sub_chunks() {
        let packet = LevelChunkPacket {
            chunk_x: 1,
            chunk_z: -1,
            dimension_id: 2,
            sub_chunk_count: 3,
            data: vec![9, 8],
            ..Default::default()
        };
        check(packet.clone(), 1001, &[2, 1, 4, 3, 0, 2, 9, 8]);
        check(packet.clone(), 2169, &[2, 1, 4, 3, 0, 0, 0, 2, 9, 8]);
        check(packet, 2225, &[2, 1, 4, 3, 0, 0, 0, 2, 9, 8, 0]);
    }

    #[test]
    fn a_chunk_whose_sub_chunks_are_requested() {
        let packet =
            |sub_chunk_limit| LevelChunkPacket { request_sub_chunks: true, sub_chunk_limit, ..Default::default() };
        check(packet(-1), 1001, &[0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0xf, 0, 0]);
        check(packet(5), 1001, &[0, 0, 0, 0xfe, 0xff, 0xff, 0xff, 0xf, 5, 0, 0, 0]);
        check(packet(5), 2169, &[0, 0, 0, 0, 1, 10, 0, 0, 0]);
    }

    #[test]
    fn blobs_of_the_cache() {
        let packet = LevelChunkPacket { cache_enabled: true, cache_blobs: vec![7], ..Default::default() };
        check(packet.clone(), 1001, &[0, 0, 0, 0, 1, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0]);
        check(packet, 2169, &[0, 0, 0, 0, 0, 1, 1, 7, 0, 0, 0, 0, 0, 0, 0, 0]);
        // More blobs than there are bytes
        assert!(LevelChunkPacket::deserialize(
            &mut Bytes::from_static(&[0, 0, 0, 0, 1, 0xff, 0xff, 0xff, 0xff, 0xf]),
            1001
        )
        .is_err());
    }
}
