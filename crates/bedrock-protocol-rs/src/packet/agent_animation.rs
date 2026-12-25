//! Agent animation packet
//!
//! Triggers animations on an agent entity (Education Edition NPC).
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AgentAnimationPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AgentAnimationPacket.java
//!
//! Packet ID: 304 (since v594)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use super::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 304
///
/// Triggers an animation on an agent entity (used in Education Edition).
///
/// @since v594
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/AgentAnimationPacket.java
#[derive(Debug, Clone, Default)]
pub struct AgentAnimationPacket {
    /// Animation type to play
    pub animation: u8,

    /// Runtime entity ID of the agent
    pub runtime_entity_id: u64,
}

impl VersionedPacket for AgentAnimationPacket {
    fn packet_id() -> u32 {
        304
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.put_u8(self.animation);
        buf.write_unsigned_var_long(self.runtime_entity_id);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let animation = buf.get_u8();
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        Ok(Self {
            animation,
            runtime_entity_id,
        })
    }
}

impl AgentAnimationPacket {
    /// Create a new agent animation packet
    pub fn new(animation: u8, runtime_entity_id: u64) -> Self {
        Self {
            animation,
            runtime_entity_id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_agent_animation_roundtrip() {
        let original = AgentAnimationPacket::new(5, 12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 594).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AgentAnimationPacket::deserialize(&mut read_buf, 594).unwrap();

        assert_eq!(decoded.animation, 5);
        assert_eq!(decoded.runtime_entity_id, 12345);
    }
}
