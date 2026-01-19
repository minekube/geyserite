//! Remove objective packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/RemoveObjectivePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/RemoveObjectivePacket.java
//!
//! Packet ID: 106

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 106
///
/// Sent to remove a scoreboard objective from the client.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/RemoveObjectivePacket.java
#[derive(Debug, Clone, Default)]
pub struct RemoveObjectivePacket {
    /// The unique identifier of the objective to remove
    pub objective_id: String,
}

impl RemoveObjectivePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 106;

    /// Create a new RemoveObjectivePacket
    pub fn new(objective_id: impl Into<String>) -> Self {
        Self {
            objective_id: objective_id.into(),
        }
    }
}

impl BedrockPacket for RemoveObjectivePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::RemoveObjective
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for RemoveObjectivePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Protocol version reserved for future version-specific serialization
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_string(&self.objective_id);
        Ok(())
    }

    // Protocol version reserved for future version-specific deserialization
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let objective_id = buf.read_string()?;
        Ok(Self { objective_id })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = RemoveObjectivePacket::new("my_objective");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = RemoveObjectivePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.objective_id, "my_objective");
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(RemoveObjectivePacket::packet_id(), 106);
    }
}
