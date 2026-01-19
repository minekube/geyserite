//! Set player game type packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetPlayerGameTypePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetPlayerGameTypePacket.java
//!
//! Packet ID: 62
//!
//! Sent to change the player's game type (survival, creative, adventure, spectator).

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 62
///
/// Sent to change a player's game type.
#[derive(Debug, Clone, Default)]
pub struct SetPlayerGameTypePacket {
    /// The game type to set
    pub game_type: i32,
}

impl SetPlayerGameTypePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 62;

    /// Create a new packet
    pub fn new(game_type: i32) -> Self {
        Self { game_type }
    }
}

impl BedrockPacket for SetPlayerGameTypePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::SetPlayerGameType
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for SetPlayerGameTypePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Protocol version reserved for future version-specific serialization
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.game_type);
        Ok(())
    }

    // Protocol version reserved for future version-specific deserialization
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            game_type: buf.read_var_int()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let original = SetPlayerGameTypePacket::new(1); // Creative

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 786).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetPlayerGameTypePacket::deserialize(&mut read_buf, 786).unwrap();

        assert_eq!(decoded.game_type, 1);
    }
}
