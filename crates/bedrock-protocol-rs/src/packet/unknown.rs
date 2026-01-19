//! Unknown packet wrapper
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UnknownPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UnknownPacket.java
//!
//! Packet ID: Variable (stored in packet_id field)
//!
//! Tier 2 packet: Simple wrapper that stores raw payload bytes for unknown/unregistered packets.
//!
//! This packet is used when the protocol encounters a packet ID that is not registered
//! in the codec. It preserves the raw payload bytes for later inspection or forwarding.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::ProtocolError;

/// Wrapper for unknown packet types
///
/// This packet is created when deserializing a packet with an unregistered ID.
/// It preserves the raw payload bytes so they can be inspected or forwarded.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UnknownPacket.java
#[derive(Debug, Clone, Default)]
pub struct UnknownPacket {
    /// The packet ID that was encountered
    pub packet_id: u32,
    /// Raw payload bytes (excludes packet ID header)
    pub payload: Vec<u8>,
}

impl UnknownPacket {
    /// Create a new UnknownPacket with the given packet ID
    pub fn new(packet_id: u32) -> Self {
        Self {
            packet_id,
            payload: Vec::new(),
        }
    }

    /// Create with packet ID and payload
    pub fn with_payload(packet_id: u32, payload: Vec<u8>) -> Self {
        Self { packet_id, payload }
    }

    /// Get the payload as a hex dump string (for debugging)
    pub fn payload_hex(&self) -> String {
        if self.payload.is_empty() {
            "empty".to_string()
        } else {
            self.payload
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}

impl std::fmt::Display for UnknownPacket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "UNKNOWN - {} - Hex: {}",
            self.packet_id,
            self.payload_hex()
        )
    }
}

impl BedrockPacket for UnknownPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for UnknownPacket {
    fn packet_id() -> u32 {
        // UnknownPacket doesn't have a fixed ID - it's determined by the packet_id field
        u32::MAX
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Write raw payload bytes
        buf.put_slice(&self.payload);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Read all remaining bytes as payload
        let payload = buf.to_vec();
        buf.advance(buf.remaining());

        Ok(Self {
            packet_id: 0, // Will be set by caller
            payload,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unknown_packet_new() {
        let packet = UnknownPacket::new(123);
        assert_eq!(packet.packet_id, 123);
        assert!(packet.payload.is_empty());
    }

    #[test]
    fn test_unknown_packet_with_payload() {
        let payload = vec![0x01, 0x02, 0x03, 0x04];
        let packet = UnknownPacket::with_payload(456, payload.clone());
        assert_eq!(packet.packet_id, 456);
        assert_eq!(packet.payload, payload);
    }

    #[test]
    fn test_payload_hex() {
        let packet = UnknownPacket::with_payload(1, vec![0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(packet.payload_hex(), "de ad be ef");

        let empty = UnknownPacket::new(1);
        assert_eq!(empty.payload_hex(), "empty");
    }

    #[test]
    fn test_display() {
        let packet = UnknownPacket::with_payload(999, vec![0xca, 0xfe]);
        let s = format!("{packet}");
        assert!(s.contains("UNKNOWN"));
        assert!(s.contains("999"));
        assert!(s.contains("ca fe"));
    }

    #[test]
    fn test_roundtrip() {
        let original = UnknownPacket::with_payload(42, vec![0x01, 0x02, 0x03, 0x04, 0x05]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let mut decoded = UnknownPacket::deserialize(&mut read_buf, 291).unwrap();
        decoded.packet_id = 42; // Set packet ID manually since deserialize doesn't know it

        assert_eq!(decoded.packet_id, original.packet_id);
        assert_eq!(decoded.payload, original.payload);
    }

    #[test]
    fn test_empty_payload() {
        let original = UnknownPacket::new(100);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        assert!(buf.is_empty());

        let mut read_buf = buf.freeze();
        let decoded = UnknownPacket::deserialize(&mut read_buf, 291).unwrap();
        assert!(decoded.payload.is_empty());
    }
}
