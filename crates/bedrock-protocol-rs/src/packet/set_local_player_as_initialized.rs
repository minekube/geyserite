//! Set local player as initialized packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetLocalPlayerAsInitializedPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetLocalPlayerAsInitializedPacket.java
//!
//! Packet ID: 113
//!
//! Sent by the client when it has finished initializing and is ready.

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 113
///
/// Sent by the client when it has finished initializing and is ready.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetLocalPlayerAsInitializedPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 113, internal = true)]
pub struct SetLocalPlayerAsInitializedPacket {
    /// The runtime entity ID of the local player
    #[wire(varulong)]
    pub runtime_entity_id: u64,
}

impl SetLocalPlayerAsInitializedPacket {
    /// Create a new packet with the given runtime entity ID
    pub fn new(runtime_entity_id: u64) -> Self {
        Self { runtime_entity_id }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_roundtrip() {
        let original = SetLocalPlayerAsInitializedPacket::new(12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetLocalPlayerAsInitializedPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
    }
}
