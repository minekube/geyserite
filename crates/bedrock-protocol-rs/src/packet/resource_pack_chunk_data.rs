//! Resource pack chunk data packet.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackChunkDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePackChunkDataPacket.java

use std::any::Any;

use bytes::{Buf, BufMut, Bytes, BytesMut};
use uuid::Uuid;

use super::resource_pack_chunk_request::{read_pack_info, write_pack_info};
use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// One server-to-client resource-pack transfer chunk.
///
/// v291 prefixes the raw chunk with an LE i32 byte length. Cloudburst changed this at
/// v388 to `BedrockCodecHelper.writeByteBuf`, whose length is an unsigned VarInt.
#[derive(Debug, Clone)]
pub struct ResourcePackChunkDataPacket {
    pub pack_id: Uuid,
    pub pack_version: Option<String>,
    pub chunk_index: i32,
    pub progress: i64,
    pub data: Vec<u8>,
}

impl Default for ResourcePackChunkDataPacket {
    fn default() -> Self {
        Self {
            pack_id: Uuid::nil(),
            pack_version: None,
            chunk_index: 0,
            progress: 0,
            data: Vec::new(),
        }
    }
}

impl BedrockPacket for ResourcePackChunkDataPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ResourcePackChunkData
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ResourcePackChunkDataPacket {
    fn packet_id() -> u32 {
        83
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        write_pack_info(buf, self.pack_id, self.pack_version.as_deref());
        buf.put_i32_le(self.chunk_index);
        buf.put_i64_le(self.progress);
        if version < 388 {
            let length = i32::try_from(self.data.len()).map_err(|_| {
                ProtocolError::SerializeError(
                    "Resource pack chunk is too large for v291".to_string(),
                )
            })?;
            buf.put_i32_le(length);
        } else {
            buf.write_unsigned_var_int(self.data.len() as u32);
        }
        buf.extend_from_slice(&self.data);
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let (pack_id, pack_version) = read_pack_info(buf)?;
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let chunk_index = buf.get_i32_le();
        let progress = buf.get_i64_le();
        let length = if version < 388 {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let length = buf.get_i32_le();
            usize::try_from(length).map_err(|_| {
                ProtocolError::DeserializeError(
                    "Negative v291 resource pack chunk length".to_string(),
                )
            })?
        } else {
            buf.read_unsigned_var_int()? as usize
        };
        if buf.remaining() < length {
            return Err(ProtocolError::BufferUnderflow);
        }

        Ok(Self {
            pack_id,
            pack_version,
            chunk_index,
            progress,
            data: buf.copy_to_bytes(length).to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packet() -> ResourcePackChunkDataPacket {
        ResourcePackChunkDataPacket {
            pack_id: Uuid::parse_str("11111111-2222-3333-4444-555555555555").unwrap(),
            pack_version: Some("2.0.0".to_string()),
            chunk_index: 2,
            progress: 524_288,
            data: vec![0xab; 300],
        }
    }

    #[test]
    fn v291_roundtrip_uses_fixed_length_prefix() {
        let original = packet();
        let mut encoded = BytesMut::new();
        original.serialize(&mut encoded, 291).unwrap();
        let mut expected_prefix = BytesMut::new();
        write_pack_info(
            &mut expected_prefix,
            original.pack_id,
            original.pack_version.as_deref(),
        );
        expected_prefix.put_i32_le(original.chunk_index);
        expected_prefix.put_i64_le(original.progress);
        expected_prefix.put_i32_le(original.data.len() as i32);
        assert_eq!(&encoded[..expected_prefix.len()], &expected_prefix[..]);
        let decoded = ResourcePackChunkDataPacket::deserialize(&mut encoded.freeze(), 291).unwrap();
        assert_eq!(decoded.pack_id, original.pack_id);
        assert_eq!(decoded.pack_version, original.pack_version);
        assert_eq!(decoded.chunk_index, original.chunk_index);
        assert_eq!(decoded.progress, original.progress);
        assert_eq!(decoded.data, original.data);
    }

    #[test]
    fn v388_roundtrip_uses_varint_length_prefix() {
        let original = packet();
        let mut encoded = BytesMut::new();
        original.serialize(&mut encoded, 388).unwrap();
        let mut expected_prefix = BytesMut::new();
        write_pack_info(
            &mut expected_prefix,
            original.pack_id,
            original.pack_version.as_deref(),
        );
        expected_prefix.put_i32_le(original.chunk_index);
        expected_prefix.put_i64_le(original.progress);
        expected_prefix.write_unsigned_var_int(original.data.len() as u32);
        assert_eq!(&encoded[..expected_prefix.len()], &expected_prefix[..]);
        let decoded = ResourcePackChunkDataPacket::deserialize(&mut encoded.freeze(), 388).unwrap();
        assert_eq!(decoded.data, original.data);
    }

    #[test]
    fn v291_rejects_negative_chunk_length() {
        let mut encoded = BytesMut::new();
        write_pack_info(&mut encoded, Uuid::nil(), None);
        encoded.put_i32_le(0);
        encoded.put_i64_le(0);
        encoded.put_i32_le(-1);
        let error =
            ResourcePackChunkDataPacket::deserialize(&mut encoded.freeze(), 291).unwrap_err();
        assert!(matches!(error, ProtocolError::DeserializeError(_)));
    }
}
