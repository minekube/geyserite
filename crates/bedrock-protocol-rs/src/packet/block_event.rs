//! Block event packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/BlockEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/BlockEventPacket.java
//!
//! Packet ID: 26
//!
//! Sent for block events like chest opening, note block playing, etc.

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 26
///
/// Sent for block events.
#[derive(Debug, Clone, Default)]
pub struct BlockEventPacket {
    /// Block X position
    pub x: i32,
    /// Block Y position
    pub y: i32,
    /// Block Z position
    pub z: i32,
    /// Event type (block-specific)
    pub event_type: i32,
    /// Event data (block-specific)
    pub event_data: i32,
}

impl BlockEventPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 26;

    /// Create a new block event packet
    pub fn new(x: i32, y: i32, z: i32, event_type: i32, event_data: i32) -> Self {
        Self {
            x,
            y,
            z,
            event_type,
            event_data,
        }
    }
}

impl BedrockPacket for BlockEventPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for BlockEventPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_var_int(self.x);
        buf.write_unsigned_var_int(self.y as u32);
        buf.write_var_int(self.z);
        buf.write_var_int(self.event_type);
        buf.write_var_int(self.event_data);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            x: buf.read_var_int()?,
            y: buf.read_unsigned_var_int()? as i32,
            z: buf.read_var_int()?,
            event_type: buf.read_var_int()?,
            event_data: buf.read_var_int()?,
        })
    }
}
