//! Refresh entitlements packet
//!
//! Triggers a refresh of player entitlements (marketplace purchases, etc.)
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RefreshEntitlementsPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RefreshEntitlementsPacket.java
//!
//! Packet ID: 199

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::ProtocolError;

/// Packet ID: 199
///
/// Triggers the client to refresh its entitlements (marketplace purchases,
/// skin packs, texture packs, etc.). This is a signal-only packet with no data.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/RefreshEntitlementsPacket.java
#[derive(Debug, Clone, Default)]
pub struct RefreshEntitlementsPacket;

impl BedrockPacket for RefreshEntitlementsPacket {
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

impl VersionedPacket for RefreshEntitlementsPacket {
    fn packet_id() -> u32 {
        199
    }

    /// Signal-only packet with no data fields. Parameters intentionally unused.
    fn serialize(&self, _: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        Ok(())
    }

    /// Signal-only packet with no data fields. Parameters intentionally unused.
    fn deserialize(_: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self)
    }
}

impl RefreshEntitlementsPacket {
    /// Create a new refresh entitlements packet
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_refresh_entitlements_roundtrip() {
        let original = RefreshEntitlementsPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 500).unwrap();

        // Should be empty
        assert_eq!(buf.len(), 0);

        let mut read_buf = buf.freeze();
        let _decoded = RefreshEntitlementsPacket::deserialize(&mut read_buf, 500).unwrap();
    }
}
