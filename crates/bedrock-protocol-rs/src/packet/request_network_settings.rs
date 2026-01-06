//! Request network settings packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RequestNetworkSettingsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RequestNetworkSettingsPacket.java
//!
//! Packet ID: 193
//! Added in v554
//!
//! Initial packet sent in the login sequence by the client. The server responds
//! with NetworkSettingsPacket to apply compression settings.

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 193
///
/// Initial packet sent by the client to request network settings.
/// The protocol version is sent as big-endian i32.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/RequestNetworkSettingsPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 193, internal = true)]
pub struct RequestNetworkSettingsPacket {
    /// The protocol version the client wants to use (big-endian i32)
    #[wire(i32be)]
    pub protocol_version: i32,
}

impl RequestNetworkSettingsPacket {
    /// Create a new request with the given protocol version
    pub fn new(protocol_version: i32) -> Self {
        Self { protocol_version }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_request_network_settings_roundtrip() {
        let original = RequestNetworkSettingsPacket::new(685);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 554).unwrap();

        // Should be exactly 4 bytes (big-endian i32)
        assert_eq!(buf.len(), 4);

        let mut read_buf = buf.freeze();
        let decoded = RequestNetworkSettingsPacket::deserialize(&mut read_buf, 554).unwrap();

        assert_eq!(decoded.protocol_version, 685);
    }

    #[test]
    fn test_big_endian_encoding() {
        let packet = RequestNetworkSettingsPacket::new(0x01020304);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 554).unwrap();

        // Big-endian: high byte first
        assert_eq!(buf.as_ref(), &[0x01, 0x02, 0x03, 0x04]);
    }
}
