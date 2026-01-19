//! Toast request packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ToastRequestPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ToastRequestPacket.java
//!
//! Packet ID: 186
//!
//! Sent to display a toast notification on the client.

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 186
///
/// Sent to display a toast notification.
#[derive(Debug, Clone, Default)]
pub struct ToastRequestPacket {
    /// The title of the toast
    pub title: String,
    /// The content/body of the toast
    pub content: String,
}

impl ToastRequestPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 186;

    /// Create a new toast request
    pub fn new(title: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            content: content.into(),
        }
    }
}

impl BedrockPacket for ToastRequestPacket {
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

impl VersionedPacket for ToastRequestPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_string(&self.title);
        buf.write_string(&self.content);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        Ok(Self {
            title: buf.read_string()?,
            content: buf.read_string()?,
        })
    }
}
