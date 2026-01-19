//! Set default game type packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetDefaultGameTypePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetDefaultGameTypePacket.java
//!
//! Packet ID: 105
//!
//! Sent to change the default game type for new players.

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 105
///
/// Sent to set the default game type for the world.
#[derive(Debug, Clone, Default)]
pub struct SetDefaultGameTypePacket {
    /// The default game type
    pub game_type: i32,
}

impl SetDefaultGameTypePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 105;

    /// Create a new packet
    pub fn new(game_type: i32) -> Self {
        Self { game_type }
    }
}

impl BedrockPacket for SetDefaultGameTypePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // No specific type defined yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for SetDefaultGameTypePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.game_type);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            game_type: buf.read_var_int()?,
        })
    }
}
