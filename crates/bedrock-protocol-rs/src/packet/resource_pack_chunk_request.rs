//! Resource pack chunk request packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackChunkRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePackChunkRequestPacket.java

use std::any::Any;

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// A client's request for one resource-pack transfer chunk.
///
/// Cloudburst serializes the UUID and optional version as a `uuid_version` string and
/// follows it with a fixed-width little-endian chunk index.
#[derive(Debug, Clone)]
pub struct ResourcePackChunkRequestPacket {
    pub pack_id: Uuid,
    pub pack_version: Option<String>,
    pub chunk_index: i32,
}

impl Default for ResourcePackChunkRequestPacket {
    fn default() -> Self {
        Self {
            pack_id: Uuid::nil(),
            pack_version: None,
            chunk_index: 0,
        }
    }
}

impl BedrockPacket for ResourcePackChunkRequestPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ResourcePackChunkRequest
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ResourcePackChunkRequestPacket {
    fn packet_id() -> u32 {
        84
    }

    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        write_pack_info(buf, self.pack_id, self.pack_version.as_deref());
        buf.put_i32_le(self.chunk_index);
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let (pack_id, pack_version) = read_pack_info(buf)?;
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Self {
            pack_id,
            pack_version,
            chunk_index: buf.get_i32_le(),
        })
    }
}

pub(crate) fn write_pack_info(buf: &mut BytesMut, pack_id: Uuid, pack_version: Option<&str>) {
    let mut info = pack_id.to_string();
    if let Some(version) = pack_version {
        info.push('_');
        info.push_str(version);
    }
    buf.write_string(&info);
}

pub(crate) fn read_pack_info(buf: &mut Bytes) -> Result<(Uuid, Option<String>), ProtocolError> {
    let info = buf.read_string()?;
    if info.len() > 100 {
        return Err(ProtocolError::DeserializeError(
            "Resource pack info exceeds Cloudburst's 100-character limit".to_string(),
        ));
    }

    let mut parts = info.splitn(3, '_');
    let id = parts.next().unwrap_or_default();
    let pack_id = Uuid::parse_str(id).map_err(|error| {
        ProtocolError::DeserializeError(format!("Invalid resource pack UUID: {error}"))
    })?;
    Ok((pack_id, parts.next().map(ToOwned::to_owned)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v291_roundtrip_preserves_pack_version_and_chunk_index() {
        let original = ResourcePackChunkRequestPacket {
            pack_id: Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap(),
            pack_version: Some("1.2.3".to_string()),
            chunk_index: -42,
        };
        let mut buffer = BytesMut::new();
        original.serialize(&mut buffer, 291).unwrap();
        let decoded =
            ResourcePackChunkRequestPacket::deserialize(&mut buffer.freeze(), 291).unwrap();

        assert_eq!(decoded.pack_id, original.pack_id);
        assert_eq!(decoded.pack_version, original.pack_version);
        assert_eq!(decoded.chunk_index, -42);
    }
}
