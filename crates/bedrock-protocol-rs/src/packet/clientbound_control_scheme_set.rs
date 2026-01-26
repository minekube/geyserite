//! Clientbound control scheme set packet
//!
//! Sent from server to client to set the player's control scheme.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundControlSchemeSetPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundControlSchemeSetPacket.java
//!
//! Serializers: v800
//!
//! Packet ID: 327 (since v800)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use super::camera_presets::ControlScheme;
use crate::types::ProtocolError;

/// Packet ID: 327
///
/// Sent from server to client to set the player's control scheme.
///
/// ## Version History
/// - v800: First introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundControlSchemeSetPacket.java
#[derive(Debug, Clone, Default)]
pub struct ClientboundControlSchemeSetPacket {
    /// The control scheme to set
    pub scheme: ControlScheme,
}

impl ClientboundControlSchemeSetPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 327;

    /// Create a new packet with the given control scheme
    pub fn new(scheme: ControlScheme) -> Self {
        Self { scheme }
    }
}

impl BedrockPacket for ClientboundControlSchemeSetPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::ClientboundControlSchemeSet
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for ClientboundControlSchemeSetPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Protocol version reserved for future version-specific serialization
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_u8(self.scheme.ordinal());
        Ok(())
    }

    // Protocol version reserved for future version-specific deserialization
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let scheme = ControlScheme::from_ordinal(buf.get_u8());
        Ok(Self { scheme })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let packet = ClientboundControlSchemeSetPacket::new(ControlScheme::CameraRelative);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ClientboundControlSchemeSetPacket::deserialize(&mut read_buf, 800).unwrap();

        assert_eq!(decoded.scheme, ControlScheme::CameraRelative);
    }

    #[test]
    fn test_all_schemes() {
        for scheme in [
            ControlScheme::LockedPlayerRelativeStrafe,
            ControlScheme::CameraRelative,
            ControlScheme::CameraRelativeStrafe,
            ControlScheme::PlayerRelative,
            ControlScheme::PlayerRelativeStrafe,
        ] {
            let packet = ClientboundControlSchemeSetPacket::new(scheme);

            let mut buf = BytesMut::new();
            packet.serialize(&mut buf, 800).unwrap();

            let mut read_buf = buf.freeze();
            let decoded = ClientboundControlSchemeSetPacket::deserialize(&mut read_buf, 800).unwrap();

            assert_eq!(decoded.scheme, scheme);
        }
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ClientboundControlSchemeSetPacket::PACKET_ID, 327);
        assert_eq!(ClientboundControlSchemeSetPacket::packet_id(), 327);
    }

    #[test]
    fn test_wire_format() {
        // Each scheme should serialize to a single byte ordinal
        let packet = ClientboundControlSchemeSetPacket::new(ControlScheme::PlayerRelative);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 800).unwrap();

        assert_eq!(buf.len(), 1);
        assert_eq!(buf[0], 3); // PlayerRelative is ordinal 3
    }
}
