//! Available entity identifiers packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AvailableEntityIdentifiersPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AvailableEntityIdentifiersPacket.java
//!
//! Serializers: v313 (unchanged through all versions)
//!
//! Packet ID: 119
//!
//! This packet is sent to provide the client with a list of available entity
//! identifiers/types. The NBT contains an array of entity definitions.

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::nbt::{read_network_nbt_compound_raw, write_network_nbt_compound_raw};
use crate::types::ProtocolError;

/// Packet ID: 119
///
/// Sent to provide entity type registry to the client.
/// Contains NBT data with entity identifiers.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AvailableEntityIdentifiersPacket.java
#[derive(Debug, Clone, Default)]
pub struct AvailableEntityIdentifiersPacket {
    /// NBT data as raw bytes for efficient roundtrip serialization.
    /// Stores the complete NBT compound tag with entity definitions in Bedrock
    /// network format.
    pub identifiers: Vec<u8>,
}

impl AvailableEntityIdentifiersPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 119;

    /// Create a new empty AvailableEntityIdentifiersPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with raw NBT data
    pub fn with_data(identifiers: Vec<u8>) -> Self {
        Self { identifiers }
    }
}

impl BedrockPacket for AvailableEntityIdentifiersPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // Not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for AvailableEntityIdentifiersPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write NBT data (empty compound if none)
        write_network_nbt_compound_raw(buf, &self.identifiers);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read NBT data, preserving raw bytes
        let identifiers = read_network_nbt_compound_raw(buf)?;
        Ok(Self { identifiers })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty() {
        let packet = AvailableEntityIdentifiersPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AvailableEntityIdentifiersPacket::deserialize(&mut read_buf, 313).unwrap();

        // Should have an empty compound tag
        assert!(!decoded.identifiers.is_empty());
    }

    #[test]
    fn test_roundtrip_with_data() {
        // Create a simple empty network NBT compound
        let nbt_data = vec![
            10, // Compound tag type
            0,  // Empty name (VarInt length = 0)
            0,  // End tag (empty compound)
        ];

        let packet = AvailableEntityIdentifiersPacket::with_data(nbt_data.clone());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AvailableEntityIdentifiersPacket::deserialize(&mut read_buf, 313).unwrap();

        // Should preserve exact bytes
        assert_eq!(decoded.identifiers, nbt_data);
    }

    #[test]
    fn test_roundtrip_with_entity_list() {
        // Network NBT with list of entity identifiers
        let nbt_data = vec![
            10, // Compound tag type
            0,  // Empty root name (VarInt length = 0)
            9,  // List tag
            8,  // Name length = 8 (VarInt)
            b'e', b'n', b't', b'i', b't', b'i', b'e', b's', // Name = "entities"
            8,    // List element type = string
            4,    // List length = 2 (signed VarInt)
            3,    // String 1 length = 3 (VarInt)
            b'p', b'i', b'g', // "pig"
            3,    // String 2 length = 3 (VarInt)
            b'c', b'o', b'w', // "cow"
            0,    // End tag
        ];

        let packet = AvailableEntityIdentifiersPacket::with_data(nbt_data.clone());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AvailableEntityIdentifiersPacket::deserialize(&mut read_buf, 313).unwrap();

        assert_eq!(decoded.identifiers, nbt_data);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AvailableEntityIdentifiersPacket::PACKET_ID, 119);
        assert_eq!(AvailableEntityIdentifiersPacket::packet_id(), 119);
    }
}
