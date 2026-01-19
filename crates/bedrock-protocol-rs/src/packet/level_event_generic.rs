//! Level event generic packet
//!
//! Triggers generic level events with NBT data payload.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelEventGenericPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelEventGenericPacket.java
//!
//! Serializers: v361
//!
//! Packet ID: 124

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 124
///
/// Triggers generic level events with NBT data payload.
/// The tag field contains event-specific data in NBT format.
///
/// ## Version History
/// - v361: First introduced
///
/// Note: This packet uses raw NBT bytes since the tag structure varies by event type.
/// The caller is responsible for encoding/decoding the NBT data.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelEventGenericPacket.java
#[derive(Debug, Clone, Default)]
pub struct LevelEventGenericPacket {
    /// Event type ID (see level_events module for common values)
    pub event_type: i32,
    /// NBT data payload (raw bytes)
    /// The structure depends on the event type
    pub tag: Vec<u8>,
}

impl LevelEventGenericPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 124;

    /// Create a new LevelEventGenericPacket
    pub fn new(event_type: i32) -> Self {
        Self {
            event_type,
            tag: Vec::new(),
        }
    }

    /// Create with NBT tag data
    pub fn with_tag(mut self, tag: Vec<u8>) -> Self {
        self.tag = tag;
        self
    }
}

impl BedrockPacket for LevelEventGenericPacket {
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

impl VersionedPacket for LevelEventGenericPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Event type as VarInt
        buf.write_var_int(self.event_type);

        // NBT tag as raw bytes
        // Note: In CloudburstMC this uses helper.writeTagValue which writes
        // the NBT in little-endian format. We just write raw bytes here.
        buf.extend_from_slice(&self.tag);

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let event_type = buf.read_var_int()?;

        // Read remaining bytes as NBT tag (raw bytes for efficient roundtrip).
        // NBT parsing is delegated to the application layer via the nbtx crate.
        let tag = buf.to_vec();

        Ok(Self { event_type, tag })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty_tag() {
        let packet = LevelEventGenericPacket::new(1000);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 361).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelEventGenericPacket::deserialize(&mut read_buf, 361).unwrap();

        assert_eq!(decoded.event_type, 1000);
        assert!(decoded.tag.is_empty());
    }

    #[test]
    fn test_roundtrip_with_tag() {
        // Minimal NBT compound tag (just the end tag)
        let nbt_data = vec![0x0a, 0x00, 0x00, 0x00]; // compound tag with empty name and end
        let packet = LevelEventGenericPacket::new(2000).with_tag(nbt_data.clone());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 361).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelEventGenericPacket::deserialize(&mut read_buf, 361).unwrap();

        assert_eq!(decoded.event_type, 2000);
        assert_eq!(decoded.tag, nbt_data);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(LevelEventGenericPacket::PACKET_ID, 124);
        assert_eq!(LevelEventGenericPacket::packet_id(), 124);
    }
}
