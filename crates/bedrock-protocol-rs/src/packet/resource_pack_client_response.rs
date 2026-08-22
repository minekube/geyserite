//! Resource pack client response packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackClientResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ResourcePackClientResponsePacket.java
//!
//! Packet ID: 8
//!
//! Sent by the client to respond to resource pack requests.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Resource pack response status
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackClientResponsePacket.Status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ResourcePackResponse {
    /// No response
    #[default]
    None = 0,
    /// Client refused resource packs
    Refused = 1,
    /// Client is requesting specific packs to download
    SendPacks = 2,
    /// Client has all packs and is ready for the stack packet
    HaveAllPacks = 3,
    /// Client has finished applying the resource pack stack
    Completed = 4,
}

impl From<u8> for ResourcePackResponse {
    fn from(value: u8) -> Self {
        match value {
            0 => ResourcePackResponse::None,
            1 => ResourcePackResponse::Refused,
            2 => ResourcePackResponse::SendPacks,
            3 => ResourcePackResponse::HaveAllPacks,
            4 => ResourcePackResponse::Completed,
            _ => ResourcePackResponse::None,
        }
    }
}

/// Packet ID: 8
///
/// Sent by the client to respond to resource pack requests.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ResourcePackClientResponsePacket.java
#[derive(Debug, Clone, Default)]
pub struct ResourcePackClientResponsePacket {
    /// The response status
    pub response: ResourcePackResponse,
    /// Pack IDs the client is requesting or has downloaded
    pub pack_ids: Vec<String>,
}

impl BedrockPacket for ResourcePackClientResponsePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ResourcePackClientResponse
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// Wire names v2168 (`ResourcePackClientResponseSerializer_v2168.RESPONSE_STATUS`) writes
/// alongside the ordinal, indexed by `status.ordinal() - 1` (the `None` status is dropped
/// entirely, shifting every other ordinal down by one). Read back and discarded by the real
/// deserializer; kept only for exact byte parity.
const RESOURCE_PACK_CLIENT_RESPONSE_V2168_NAMES: [&str; 4] =
    ["cancel", "downloading", "downloadingfinished", "resourcepackstackfinished"];

impl VersionedPacket for ResourcePackClientResponsePacket {
    fn packet_id() -> u32 {
        8
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 2168 {
            return self.serialize_v2168(buf);
        }

        buf.put_u8(self.response as u8);

        // Pack IDs as short array (u16 length)
        buf.put_u16_le(self.pack_ids.len() as u16);
        for pack_id in &self.pack_ids {
            buf.write_string(pack_id);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        if version >= 2168 {
            return Self::deserialize_v2168(buf);
        }

        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let response = ResourcePackResponse::from(buf.get_u8());

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let pack_count = buf.get_u16_le() as usize;

        let mut pack_ids = Vec::with_capacity(pack_count);
        for _ in 0..pack_count {
            pack_ids.push(buf.read_string()?);
        }

        Ok(Self { response, pack_ids })
    }
}

impl ResourcePackClientResponsePacket {
    /// v2168 (`ResourcePackClientResponseSerializer_v2168`) drops the `None` status entirely
    /// (shifting every other ordinal down by one), writes the ordinal as an unsigned VarInt
    /// with a redundant status-name string alongside it, and sends the pack-ID array (now
    /// VarInt-count-prefixed instead of `u16` LE) only for `SendPacks` - the same rule Java
    /// enforces via its early `return`. Real Bedrock clients never send `None` at this
    /// version; matching Java, this crate does not define behavior for that case.
    fn serialize_v2168(&self, buf: &mut BytesMut) -> Result<(), ProtocolError> {
        if self.response == ResourcePackResponse::None {
            return Err(ProtocolError::SerializeError(
                "ResourcePackClientResponsePacket: v2168 has no wire representation for ResourcePackResponse::None".into(),
            ));
        }

        let ordinal = self.response as u8 - 1;
        buf.write_unsigned_var_int(ordinal as u32);
        buf.write_string(RESOURCE_PACK_CLIENT_RESPONSE_V2168_NAMES[ordinal as usize]);

        if self.response != ResourcePackResponse::SendPacks {
            return Ok(());
        }

        buf.write_unsigned_var_int(self.pack_ids.len() as u32);
        for pack_id in &self.pack_ids {
            buf.write_string(pack_id);
        }

        Ok(())
    }

    fn deserialize_v2168(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let ordinal = buf.read_unsigned_var_int()?;
        let response = ResourcePackResponse::from(ordinal as u8 + 1);
        let _status_name = buf.read_string()?;

        if response != ResourcePackResponse::SendPacks {
            return Ok(Self {
                response,
                pack_ids: Vec::new(),
            });
        }

        let count = buf.read_unsigned_var_int()? as usize;
        let mut pack_ids = Vec::with_capacity(count.min(4096));
        for _ in 0..count {
            pack_ids.push(buf.read_string()?);
        }

        Ok(Self { response, pack_ids })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = ResourcePackClientResponsePacket {
            response: ResourcePackResponse::HaveAllPacks,
            pack_ids: vec!["pack1".to_string(), "pack2".to_string()],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackClientResponsePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.response, ResourcePackResponse::HaveAllPacks);
        assert_eq!(decoded.pack_ids.len(), 2);
    }

    #[test]
    fn test_roundtrip_v2168_send_packs_carries_pack_ids() {
        let original = ResourcePackClientResponsePacket {
            response: ResourcePackResponse::SendPacks,
            pack_ids: vec!["pack1".to_string(), "pack2".to_string()],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackClientResponsePacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.response, ResourcePackResponse::SendPacks);
        assert_eq!(decoded.pack_ids, vec!["pack1".to_string(), "pack2".to_string()]);
    }

    #[test]
    fn test_roundtrip_v2168_have_all_packs_has_no_pack_id_array() {
        let original = ResourcePackClientResponsePacket {
            response: ResourcePackResponse::HaveAllPacks,
            pack_ids: Vec::new(),
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackClientResponsePacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.response, ResourcePackResponse::HaveAllPacks);
        assert!(decoded.pack_ids.is_empty());
    }

    #[test]
    fn test_roundtrip_v2168_completed_and_refused() {
        for response in [ResourcePackResponse::Completed, ResourcePackResponse::Refused] {
            let original = ResourcePackClientResponsePacket {
                response,
                pack_ids: Vec::new(),
            };
            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 2168).unwrap();
            let mut read_buf = buf.freeze();
            let decoded = ResourcePackClientResponsePacket::deserialize(&mut read_buf, 2168).unwrap();
            assert!(read_buf.is_empty());
            assert_eq!(decoded.response, response);
        }
    }

    #[test]
    fn test_v2168_none_status_is_rejected() {
        let original = ResourcePackClientResponsePacket {
            response: ResourcePackResponse::None,
            pack_ids: Vec::new(),
        };
        let mut buf = BytesMut::new();
        let result = original.serialize(&mut buf, 2168);
        assert!(matches!(result, Err(ProtocolError::SerializeError(_))));
    }
}
