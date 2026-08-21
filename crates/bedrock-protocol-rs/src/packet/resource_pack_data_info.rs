//! Resource pack data info packet
//!
//! Provides information about a resource pack's data transfer.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackDataInfoPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePackDataInfoPacket.java
//!
//! Packet ID: 82

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Resource pack type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ResourcePackType {
    #[default]
    Invalid = 0,
    Addon = 1,
    Cached = 2,
    CopyProtected = 3,
    Behavior = 4,
    PersonaPiece = 5,
    Resources = 6,
    Skins = 7,
    WorldTemplate = 8,
}

impl TryFrom<u8> for ResourcePackType {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Invalid),
            1 => Ok(Self::Addon),
            2 => Ok(Self::Cached),
            3 => Ok(Self::CopyProtected),
            4 => Ok(Self::Behavior),
            5 => Ok(Self::PersonaPiece),
            6 => Ok(Self::Resources),
            7 => Ok(Self::Skins),
            8 => Ok(Self::WorldTemplate),
            _ => Err(ProtocolError::InvalidEnumValue(value as i32)),
        }
    }
}

/// Packet ID: 82
///
/// Provides data transfer information for a resource pack.
/// The UUID and version are sent as a combined string "uuid_version".
///
/// @since v291
/// Premium and type fields added in v361
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackDataInfoPacket.java
#[derive(Debug, Clone, Default)]
pub struct ResourcePackDataInfoPacket {
    /// Pack UUID
    pub pack_id: String,

    /// Pack version (optional)
    pub pack_version: Option<String>,

    /// Maximum chunk size for data transfer
    pub max_chunk_size: u32,

    /// Total number of chunks
    pub chunk_count: u32,

    /// Compressed size of the pack
    pub compressed_pack_size: i64,

    /// SHA256 hash of the pack
    pub hash: Vec<u8>,

    /// Whether this is a premium pack (v361+)
    pub premium: bool,

    /// Type of resource pack (v361+)
    pub pack_type: ResourcePackType,
}

impl BedrockPacket for ResourcePackDataInfoPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ResourcePackDataInfo
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ResourcePackDataInfoPacket {
    fn packet_id() -> u32 {
        82
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Write pack info as "uuid_version" string
        let pack_info = match &self.pack_version {
            Some(ver) => format!("{}_{}", self.pack_id, ver),
            None => self.pack_id.clone(),
        };
        buf.write_string(&pack_info);

        buf.put_u32_le(self.max_chunk_size);
        buf.put_u32_le(self.chunk_count);
        buf.put_i64_le(self.compressed_pack_size);

        buf.write_unsigned_var_int(self.hash.len() as u32);
        buf.extend_from_slice(&self.hash);

        // v361+ adds premium and type
        if version >= 361 {
            buf.put_u8(if self.premium { 1 } else { 0 });
            buf.put_u8(self.pack_type as u8);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let pack_info = buf.read_string()?;
        let mut parts = pack_info.splitn(2, '_');
        let pack_id = parts.next().unwrap_or("").to_string();
        let pack_version = parts.next().map(String::from);

        if buf.remaining() < 16 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let max_chunk_size = buf.get_u32_le();
        let chunk_count = buf.get_u32_le();
        let compressed_pack_size = buf.get_i64_le();

        let hash_len = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < hash_len {
            return Err(ProtocolError::BufferUnderflow);
        }
        let hash = buf.copy_to_bytes(hash_len).to_vec();

        let (premium, pack_type) = if version >= 361 {
            if buf.remaining() < 2 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let premium = buf.get_u8() != 0;
            let pack_type = ResourcePackType::try_from(buf.get_u8())?;
            (premium, pack_type)
        } else {
            (false, ResourcePackType::Invalid)
        };

        Ok(Self {
            pack_id,
            pack_version,
            max_chunk_size,
            chunk_count,
            compressed_pack_size,
            hash,
            premium,
            pack_type,
        })
    }
}

impl ResourcePackDataInfoPacket {
    /// Create a new resource pack data info packet
    pub fn new(
        pack_id: impl Into<String>,
        pack_version: Option<String>,
        max_chunk_size: u32,
        chunk_count: u32,
        compressed_pack_size: i64,
        hash: Vec<u8>,
    ) -> Self {
        Self {
            pack_id: pack_id.into(),
            pack_version,
            max_chunk_size,
            chunk_count,
            compressed_pack_size,
            hash,
            premium: false,
            pack_type: ResourcePackType::Invalid,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resource_pack_data_info_v291_roundtrip() {
        let original = ResourcePackDataInfoPacket::new(
            "12345678-1234-1234-1234-123456789012",
            Some("1.0.0".to_string()),
            1024,
            10,
            10240,
            vec![0x01, 0x02, 0x03, 0x04],
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackDataInfoPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.pack_id, "12345678-1234-1234-1234-123456789012");
        assert_eq!(decoded.pack_version, Some("1.0.0".to_string()));
        assert_eq!(decoded.max_chunk_size, 1024);
        assert_eq!(decoded.chunk_count, 10);
        assert_eq!(decoded.compressed_pack_size, 10240);
        assert_eq!(decoded.hash, vec![0x01, 0x02, 0x03, 0x04]);
    }

    #[test]
    fn test_resource_pack_data_info_v361_roundtrip() {
        let mut original = ResourcePackDataInfoPacket::new(
            "12345678-1234-1234-1234-123456789012",
            None,
            2048,
            5,
            5120,
            vec![0xAA, 0xBB],
        );
        original.premium = true;
        original.pack_type = ResourcePackType::Resources;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 361).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackDataInfoPacket::deserialize(&mut read_buf, 361).unwrap();

        assert!(decoded.premium);
        assert_eq!(decoded.pack_type, ResourcePackType::Resources);
        assert_eq!(decoded.pack_version, None);
    }
}
