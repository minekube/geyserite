//! NetworkStackLatency packet - for latency measurement
//!
//! This demonstrates the 3-tier serialization system with the proc macro.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/NetworkStackLatencyPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/NetworkStackLatencyPacket.java

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 115
///
/// Used to measure network latency between client and server.
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 115, internal = true)]
pub struct NetworkStackLatencyPacket {
    /// The timestamp when the packet was sent
    pub timestamp: i64,

    /// Whether this packet needs a response
    pub needs_response: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::BytesMut;
    use crate::packet::VersionedPacket;

    #[test]
    fn test_network_stack_latency_roundtrip() {
        let packet = NetworkStackLatencyPacket {
            timestamp: 123456789,
            needs_response: true,
        };

        // Test serialization
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        // Test deserialization
        let mut read_buf = buf.freeze();
        let decoded = NetworkStackLatencyPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(packet.timestamp, decoded.timestamp);
        assert_eq!(packet.needs_response, decoded.needs_response);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(NetworkStackLatencyPacket::packet_id(), 115);
        assert_eq!(NetworkStackLatencyPacket::PACKET_ID, 115);
    }
}
