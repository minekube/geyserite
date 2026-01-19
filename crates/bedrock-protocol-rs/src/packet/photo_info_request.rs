//! Photo info request packet
//!
//! Client request for photo information.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PhotoInfoRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PhotoInfoRequestPacket.java
//!
//! Packet ID: 173

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 173
///
/// Sent by the client to request information about a photo.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PhotoInfoRequestPacket.java
#[derive(Debug, Clone, Default)]
pub struct PhotoInfoRequestPacket {
    /// Photo identifier
    pub photo_id: i64,
}

impl BedrockPacket for PhotoInfoRequestPacket {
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

impl VersionedPacket for PhotoInfoRequestPacket {
    fn packet_id() -> u32 {
        173
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_long(self.photo_id);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let photo_id = buf.read_var_long()?;
        Ok(Self { photo_id })
    }
}

impl PhotoInfoRequestPacket {
    /// Create a new photo info request
    pub fn new(photo_id: i64) -> Self {
        Self { photo_id }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_photo_info_request_roundtrip() {
        let original = PhotoInfoRequestPacket::new(12345678);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 471).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PhotoInfoRequestPacket::deserialize(&mut read_buf, 471).unwrap();

        assert_eq!(decoded.photo_id, 12345678);
    }

    #[test]
    fn test_negative_photo_id() {
        let original = PhotoInfoRequestPacket::new(-1);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 471).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PhotoInfoRequestPacket::deserialize(&mut read_buf, 471).unwrap();

        assert_eq!(decoded.photo_id, -1);
    }
}
