//! Remove entity packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RemoveEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RemoveEntityPacket.java
//!
//! Packet ID: 14

use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};
use bytes::{Bytes, BytesMut};

/// Packet ID: 14
///
/// Sent by the server to remove an entity from the client.
/// The unique entity ID is the server's persistent ID for the entity.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/RemoveEntityPacket.java
#[derive(Debug, Clone, Default)]
pub struct RemoveEntityPacket {
    /// The server's unique entity ID (not runtime ID)
    /// This is a signed VarLong using zigzag encoding
    pub unique_entity_id: i64,
}

impl RemoveEntityPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 14;

    /// Create a new RemoveEntityPacket
    pub fn new(unique_entity_id: i64) -> Self {
        Self { unique_entity_id }
    }
}

impl VersionedPacket for RemoveEntityPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // CloudburstMC uses VarInts.writeLong which is zigzag encoded
        buf.write_var_long(self.unique_entity_id);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let unique_entity_id = buf.read_var_long()?;
        Ok(Self { unique_entity_id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_remove_entity_roundtrip() {
        let original = RemoveEntityPacket::new(12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RemoveEntityPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.unique_entity_id, 12345);
    }

    #[test]
    fn test_remove_entity_negative_id() {
        // Entity IDs can be negative in some edge cases
        let original = RemoveEntityPacket::new(-1);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RemoveEntityPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.unique_entity_id, -1);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(RemoveEntityPacket::packet_id(), 14);
        assert_eq!(RemoveEntityPacket::PACKET_ID, 14);
    }
}
