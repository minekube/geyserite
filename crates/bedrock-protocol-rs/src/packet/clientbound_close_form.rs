//! Clientbound close form packet
//!
//! Closes any open form/dialog on the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundCloseFormPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ClientboundCloseFormPacket.java
//!
//! Packet ID: 310 (since v686)

use bytes::{Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::ProtocolError;

/// Packet ID: 310
///
/// Closes any open form/dialog on the client. This is a signal-only packet
/// with no data fields.
///
/// @since v686
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ClientboundCloseFormPacket.java
#[derive(Debug, Clone, Default)]
pub struct ClientboundCloseFormPacket;

impl VersionedPacket for ClientboundCloseFormPacket {
    fn packet_id() -> u32 {
        310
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

impl ClientboundCloseFormPacket {
    /// Create a new close form packet
    pub fn new() -> Self {
        Self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clientbound_close_form_roundtrip() {
        let original = ClientboundCloseFormPacket::new();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 686).unwrap();

        // Should be empty
        assert_eq!(buf.len(), 0);

        let mut read_buf = buf.freeze();
        let _decoded = ClientboundCloseFormPacket::deserialize(&mut read_buf, 686).unwrap();
    }
}
