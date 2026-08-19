//! Sync entity property packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SyncEntityPropertyPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SyncEntityPropertyPacket.java
//!
//! Packet ID: 165
//!
//! Synchronizes entity properties using NBT data. Added in v440.

use crate::packet::VersionedPacket;
use crate::types::nbt::{read_network_nbt_compound_raw, write_network_nbt_compound_raw};
use crate::types::ProtocolError;
use bytes::{Bytes, BytesMut};

/// Packet ID: 165
///
/// Synchronizes entity properties using NBT data.
///
/// ## Version History
/// - v440: Introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SyncEntityPropertyPacket.java
#[derive(Debug, Clone, Default)]
pub struct SyncEntityPropertyPacket {
    /// NBT data as raw bytes for efficient roundtrip serialization.
    /// Stores the complete NBT compound tag with entity properties in
    /// Bedrock network format.
    pub data: Vec<u8>,
}

impl SyncEntityPropertyPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 165;

    /// Create a new empty SyncEntityPropertyPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with raw NBT data
    pub fn with_data(data: Vec<u8>) -> Self {
        Self { data }
    }
}

impl VersionedPacket for SyncEntityPropertyPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write NBT data (empty compound if none)
        write_network_nbt_compound_raw(buf, &self.data);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read NBT data, preserving raw bytes
        let data = read_network_nbt_compound_raw(buf)?;
        Ok(Self { data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty() {
        let packet = SyncEntityPropertyPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 440).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SyncEntityPropertyPacket::deserialize(&mut read_buf, 440).unwrap();

        // Should have empty compound
        assert!(!decoded.data.is_empty());
    }

    #[test]
    fn test_roundtrip_with_data() {
        // Create a simple empty network NBT compound
        let nbt_data = vec![
            10, // Compound tag type
            0,  // Empty name (VarInt length = 0)
            0,  // End tag (empty compound for simplicity)
        ];

        let packet = SyncEntityPropertyPacket::with_data(nbt_data.clone());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 440).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SyncEntityPropertyPacket::deserialize(&mut read_buf, 440).unwrap();

        // Should preserve exact bytes
        assert_eq!(decoded.data, nbt_data);
    }

    #[test]
    fn test_roundtrip_with_property_data() {
        // Network NBT compound with entity property
        let nbt_data = vec![
            10, // Compound tag type
            0,  // Empty root name (VarInt length = 0)
            5,  // Float tag
            5,  // Name length = 5 (VarInt)
            b's', b'p', b'e', b'e', b'd', // Name = "speed"
            0, 0, 128, 63, // Value = 1.0f (LE f32)
            0,  // End tag
        ];

        let packet = SyncEntityPropertyPacket::with_data(nbt_data.clone());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 440).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SyncEntityPropertyPacket::deserialize(&mut read_buf, 440).unwrap();

        assert_eq!(decoded.data, nbt_data);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(SyncEntityPropertyPacket::packet_id(), 165);
    }
}
