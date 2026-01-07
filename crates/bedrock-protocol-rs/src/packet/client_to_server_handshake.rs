//! Client to server handshake packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientToServerHandshakePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientToServerHandshakePacket.java
//!
//! Packet ID: 4
//!
//! Sent by the client to complete the encryption handshake.

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 4
///
/// Sent by the client to complete the encryption handshake.
/// This packet has no payload - it's just a signal that the client
/// has received the ServerToClientHandshake and enabled encryption.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientToServerHandshakePacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 4, internal = true)]
pub struct ClientToServerHandshakePacket {
    // Empty packet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_roundtrip() {
        let original = ClientToServerHandshakePacket::default();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        // Should be empty
        assert_eq!(buf.len(), 0);

        let mut read_buf = buf.freeze();
        let _decoded = ClientToServerHandshakePacket::deserialize(&mut read_buf, 291).unwrap();
    }
}
