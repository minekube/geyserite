//! Login packet
//!
//! Sent by the client to authenticate with the server.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LoginPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LoginPacket.java
//!
//! Serializers: v291, v818
//!
//! Packet ID: 1
//!
//! The login packet contains JWT tokens for authentication.
//! - authChainData: JSON containing a "chain" array of JWT strings signed by Mojang
//! - clientDataJwt: JWT containing client information (skin, device, etc.) signed by client

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 1
///
/// Sent by the client to authenticate with the server.
///
/// ## Version History
/// - v291: Initial version
/// - v818: Minor changes to structure
///
/// ## Wire Format
/// - protocolVersion: big-endian i32
/// - payload length: unsigned VarInt
/// - authChainData length: little-endian i32
/// - authChainData: UTF-8 string (JSON with "chain" array of JWTs)
/// - clientDataJwt length: little-endian i32
/// - clientDataJwt: UTF-8 string (single JWT)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LoginPacket.java
#[derive(Debug, Clone, Default)]
pub struct LoginPacket {
    /// Protocol version the client is using
    pub protocol_version: i32,
    /// JSON containing the authentication chain (array of JWTs from Mojang)
    /// Format: {"chain": ["jwt1", "jwt2", "jwt3"]}
    pub auth_chain_data: String,
    /// Client data JWT signed by the client (contains skin, device info, etc.)
    pub client_data_jwt: String,
}

impl LoginPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 1;

    /// Create a new LoginPacket
    pub fn new(protocol_version: i32, auth_chain_data: String, client_data_jwt: String) -> Self {
        Self {
            protocol_version,
            auth_chain_data,
            client_data_jwt,
        }
    }
}

impl BedrockPacket for LoginPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Login
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for LoginPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, _version: i32) -> Result<(), ProtocolError> {
        // Protocol version (big-endian i32)
        buf.put_i32(self.protocol_version);

        // Calculate payload length
        let auth_bytes = self.auth_chain_data.as_bytes();
        let client_bytes = self.client_data_jwt.as_bytes();
        let payload_length = 4 + auth_bytes.len() + 4 + client_bytes.len();

        // Write payload length as unsigned VarInt
        buf.write_unsigned_var_int(payload_length as u32);

        // Auth chain data (little-endian i32 length + string)
        buf.put_i32_le(auth_bytes.len() as i32);
        buf.extend_from_slice(auth_bytes);

        // Client data JWT (little-endian i32 length + string)
        buf.put_i32_le(client_bytes.len() as i32);
        buf.extend_from_slice(client_bytes);

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _version: i32) -> Result<Self, ProtocolError> {
        // Protocol version (big-endian i32)
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let protocol_version = buf.get_i32();

        // Payload length
        let payload_length = buf.read_unsigned_var_int()? as usize;
        if buf.remaining() < payload_length {
            return Err(ProtocolError::BufferUnderflow);
        }

        // Auth chain data
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let auth_length = buf.get_i32_le() as usize;
        if buf.remaining() < auth_length {
            return Err(ProtocolError::BufferUnderflow);
        }
        let auth_chain_data = String::from_utf8(buf.copy_to_bytes(auth_length).to_vec())
            .map_err(|_| ProtocolError::DeserializeError("Invalid UTF-8 in auth chain".to_string()))?;

        // Client data JWT
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let client_length = buf.get_i32_le() as usize;
        if buf.remaining() < client_length {
            return Err(ProtocolError::BufferUnderflow);
        }
        let client_data_jwt = String::from_utf8(buf.copy_to_bytes(client_length).to_vec())
            .map_err(|_| ProtocolError::DeserializeError("Invalid UTF-8 in client JWT".to_string()))?;

        Ok(Self {
            protocol_version,
            auth_chain_data,
            client_data_jwt,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let packet = LoginPacket::new(
            649,
            r#"{"chain":["eyJ0eXAiOiJKV1QiLCJhbGciOiJFUzM4NCJ9"]}"#.to_string(),
            "eyJ0eXAiOiJKV1QiLCJhbGciOiJFUzM4NCJ9".to_string(),
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LoginPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.protocol_version, 649);
        assert!(decoded.auth_chain_data.contains("chain"));
        assert!(decoded.client_data_jwt.starts_with("eyJ"));
    }

    #[test]
    fn test_empty_strings() {
        let packet = LoginPacket::new(291, String::new(), String::new());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LoginPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.protocol_version, 291);
        assert!(decoded.auth_chain_data.is_empty());
        assert!(decoded.client_data_jwt.is_empty());
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(LoginPacket::PACKET_ID, 1);
        assert_eq!(LoginPacket::packet_id(), 1);
    }
}
