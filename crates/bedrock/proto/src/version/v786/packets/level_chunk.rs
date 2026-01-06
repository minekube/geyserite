use bedrockrs_macros::gamepacket;
use bedrockrs_proto_core::ProtoCodec;
use bedrockrs_proto_core::error::ProtoCodecError;
use std::io::{Cursor, Read, Write};

/// Level chunk packet - sends chunk data to the client
///
/// This packet sends a full chunk's worth of block and biome data.
/// The format follows Bedrock's chunk encoding:
/// - Chunk position and dimension
/// - Sub-chunk count (number of 16x16x16 sections)
/// - Optional caching information
/// - Raw chunk data (sections + biomes + border blocks + block entities)
#[gamepacket(id = 58)]
#[derive(Clone, Debug)]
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
}

impl ProtoCodec for LevelChunkPacket {
    fn get_size_prediction(&self) -> usize {
        // Estimate: 5 bytes each for chunk_x, chunk_z, dimension_id (VarInt)
        // + 5 bytes for sub_chunk_count (VarUInt) + 1 byte for cache_enabled
        // + data length + length prefix
        16 + 5 + self.data.len()
    }

    fn proto_serialize(&self, stream: &mut Vec<u8>) -> Result<(), ProtoCodecError> {
        // Write chunk position as VarInts
        write_varint(stream, self.chunk_x)?;
        write_varint(stream, self.chunk_z)?;

        // Write dimension ID as VarInt
        write_varint(stream, self.dimension_id)?;

        // Write sub-chunk count as VarUInt
        write_varuint(stream, self.sub_chunk_count)?;

        // Write cache enabled flag
        stream.write_all(&[if self.cache_enabled { 1 } else { 0 }])?;

        // If caching is enabled, write blob hashes
        if self.cache_enabled {
            write_varuint(stream, self.cache_blobs.len() as u32)?;
            for &blob in &self.cache_blobs {
                stream.write_all(&blob.to_le_bytes())?;
            }
        }

        // Write raw chunk data length and data
        write_varuint(stream, self.data.len() as u32)?;
        stream.write_all(&self.data)?;

        Ok(())
    }

    fn proto_deserialize(stream: &mut Cursor<&[u8]>) -> Result<Self, ProtoCodecError> {
        // Read chunk position
        let chunk_x = read_varint(stream)?;
        let chunk_z = read_varint(stream)?;

        // Read dimension ID
        let dimension_id = read_varint(stream)?;

        // Read sub-chunk count
        let sub_chunk_count = read_varuint(stream)?;

        // Read cache enabled flag
        let mut cache_flag = [0u8; 1];
        stream.read_exact(&mut cache_flag)?;
        let cache_enabled = cache_flag[0] != 0;

        // Read cache blobs if enabled
        let cache_blobs = if cache_enabled {
            let count = read_varuint(stream)? as usize;
            let mut blobs = Vec::with_capacity(count);
            for _ in 0..count {
                let mut blob_bytes = [0u8; 8];
                stream.read_exact(&mut blob_bytes)?;
                blobs.push(u64::from_le_bytes(blob_bytes));
            }
            blobs
        } else {
            Vec::new()
        };

        // Read chunk data
        let data_len = read_varuint(stream)? as usize;
        let mut data = vec![0u8; data_len];
        stream.read_exact(&mut data)?;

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

// VarInt encoding helpers
fn write_varint(stream: &mut Vec<u8>, mut value: i32) -> Result<(), ProtoCodecError> {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 && value != -1 {
            byte |= 0x80;
        }
        stream.push(byte);
        if value == 0 || value == -1 {
            break;
        }
    }
    Ok(())
}

fn write_varuint(stream: &mut Vec<u8>, mut value: u32) -> Result<(), ProtoCodecError> {
    loop {
        let mut byte = (value & 0x7F) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        stream.push(byte);
        if value == 0 {
            break;
        }
    }
    Ok(())
}

fn read_varint(stream: &mut Cursor<&[u8]>) -> Result<i32, ProtoCodecError> {
    let mut result: i32 = 0;
    let mut shift = 0;
    loop {
        let mut byte = [0u8; 1];
        stream.read_exact(&mut byte)?;
        let byte = byte[0];
        result |= ((byte & 0x7F) as i32) << shift;
        if byte & 0x80 == 0 {
            // Sign extend if negative
            if shift < 32 && (byte & 0x40) != 0 {
                result |= !0 << (shift + 7);
            }
            break;
        }
        shift += 7;
        if shift >= 35 {
            return Err(ProtoCodecError::IOError(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "VarInt too large",
            )));
        }
    }
    Ok(result)
}

fn read_varuint(stream: &mut Cursor<&[u8]>) -> Result<u32, ProtoCodecError> {
    let mut result: u32 = 0;
    let mut shift = 0;
    loop {
        let mut byte = [0u8; 1];
        stream.read_exact(&mut byte)?;
        let byte = byte[0];
        result |= ((byte & 0x7F) as u32) << shift;
        if byte & 0x80 == 0 {
            break;
        }
        shift += 7;
        if shift >= 35 {
            return Err(ProtoCodecError::IOError(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "VarUInt too large",
            )));
        }
    }
    Ok(result)
}