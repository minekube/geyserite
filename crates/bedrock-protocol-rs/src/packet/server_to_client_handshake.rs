//! Server to client handshake packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerToClientHandshakePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerToClientHandshakePacket.java
//!
//! Packet ID: 3
//! Added in v291
//!
//! Sent by the server to complete Diffie-Hellman key exchange for encryption.
//! This packet is sent in plain text (no encryption).

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 3
///
/// Server to client handshake containing a JWT for encryption key exchange.
/// This packet is always sent unencrypted.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerToClientHandshakePacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 3, internal = true)]
pub struct ServerToClientHandshakePacket {
    /// JWT containing the server's public key and salt for encryption
    pub jwt: String,
}

impl ServerToClientHandshakePacket {
    /// Create a new handshake packet with the given JWT
    pub fn new(jwt: impl Into<String>) -> Self {
        Self { jwt: jwt.into() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_server_to_client_handshake_roundtrip() {
        let jwt =
            "eyJhbGciOiJFUzM4NCIsIng1dSI6Ik1IWXdFQVlIS29aSXpqMENBUVlGSzRFRUFDSURZZ0FFIn0.eyJzYWx0IjoiYWJjZGVmIn0.sig";
        let original = ServerToClientHandshakePacket::new(jwt);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerToClientHandshakePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.jwt, jwt);
    }

    #[test]
    fn test_empty_jwt() {
        let original = ServerToClientHandshakePacket::new("");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerToClientHandshakePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.jwt, "");
    }
}
