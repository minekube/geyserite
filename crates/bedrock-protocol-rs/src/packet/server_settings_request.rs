//! Server settings request packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerSettingsRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerSettingsRequestPacket.java
//!
//! Packet ID: 102

use bytes::{Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::ProtocolError;

/// Packet ID: 102
///
/// Sent by the client to request server settings form.
/// The server responds with ServerSettingsResponsePacket containing a custom form.
///
/// This packet has no payload.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerSettingsRequestPacket.java
#[derive(Debug, Clone, Default)]
pub struct ServerSettingsRequestPacket;

impl ServerSettingsRequestPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 102;

    /// Create a new ServerSettingsRequestPacket
    pub fn new() -> Self {
        Self
    }
}

impl VersionedPacket for ServerSettingsRequestPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    /// Signal-only packet with no payload. Parameters intentionally unused.
    fn serialize(&self, _: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        Ok(())
    }

    /// Signal-only packet with no payload. Parameters intentionally unused.
    fn deserialize(_: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = ServerSettingsRequestPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        // Empty packet
        assert!(buf.is_empty());

        let mut read_buf = buf.freeze();
        let _decoded = ServerSettingsRequestPacket::deserialize(&mut read_buf, 291).unwrap();
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ServerSettingsRequestPacket::packet_id(), 102);
        assert_eq!(ServerSettingsRequestPacket::PACKET_ID, 102);
    }
}
