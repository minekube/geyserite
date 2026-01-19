//! Take item entity packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/TakeItemEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/TakeItemEntityPacket.java
//!
//! Packet ID: 17
//!
//! Sent when an entity picks up an item entity.

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 17
///
/// Sent when an entity picks up an item.
#[derive(Debug, Clone, Default)]
pub struct TakeItemEntityPacket {
    /// Runtime entity ID of the item being picked up
    pub item_runtime_entity_id: u64,
    /// Runtime entity ID of the entity picking up the item
    pub runtime_entity_id: u64,
}

impl TakeItemEntityPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 17;

    /// Create a new packet
    pub fn new(item_runtime_entity_id: u64, runtime_entity_id: u64) -> Self {
        Self {
            item_runtime_entity_id,
            runtime_entity_id,
        }
    }
}

impl BedrockPacket for TakeItemEntityPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::TakeItemEntity
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for TakeItemEntityPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_long(self.item_runtime_entity_id);
        buf.write_unsigned_var_long(self.runtime_entity_id);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            item_runtime_entity_id: buf.read_unsigned_var_long()?,
            runtime_entity_id: buf.read_unsigned_var_long()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let packet = TakeItemEntityPacket::new(12345, 67890);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TakeItemEntityPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.item_runtime_entity_id, 12345);
        assert_eq!(decoded.runtime_entity_id, 67890);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(TakeItemEntityPacket::PACKET_ID, 17);
        assert_eq!(TakeItemEntityPacket::packet_id(), 17);
    }
}
