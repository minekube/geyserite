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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ResourcePackResponse {
    /// No response / cancel
    #[default]
    Cancel = 0,
    /// Client is waiting for more packs
    Downloading = 1,
    /// Client has all packs and is ready
    DownloadingFinished = 2,
    /// Client has finished applying packs
    ResourcePackStackFinished = 3,
}

impl From<u8> for ResourcePackResponse {
    fn from(value: u8) -> Self {
        match value {
            0 => ResourcePackResponse::Cancel,
            1 => ResourcePackResponse::Downloading,
            2 => ResourcePackResponse::DownloadingFinished,
            3 => ResourcePackResponse::ResourcePackStackFinished,
            _ => ResourcePackResponse::Cancel,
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

impl VersionedPacket for ResourcePackClientResponsePacket {
    fn packet_id() -> u32 {
        8
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_u8(self.response as u8);

        // Pack IDs as short array (u16 length)
        buf.put_u16_le(self.pack_ids.len() as u16);
        for pack_id in &self.pack_ids {
            buf.write_string(pack_id);
        }

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = ResourcePackClientResponsePacket {
            response: ResourcePackResponse::DownloadingFinished,
            pack_ids: vec!["pack1".to_string(), "pack2".to_string()],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ResourcePackClientResponsePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.response, ResourcePackResponse::DownloadingFinished);
        assert_eq!(decoded.pack_ids.len(), 2);
    }
}
