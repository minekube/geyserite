//! Filter text packet
//!
//! Text filtering request/response for chat moderation.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/FilterTextPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/FilterTextPacket.java
//!
//! Packet ID: 163 (since v422)

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 163
///
/// Used for text filtering/moderation. Can be sent by client to request
/// filtering or by server with filtered result.
///
/// @since v422
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/FilterTextPacket.java
#[derive(Debug, Clone, Default)]
pub struct FilterTextPacket {
    /// The text to filter or filtered text
    pub text: String,

    /// True if this is a server response, false if client request
    pub from_server: bool,
}

impl BedrockPacket for FilterTextPacket {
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

impl VersionedPacket for FilterTextPacket {
    fn packet_id() -> u32 {
        163
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_string(&self.text);
        buf.put_u8(if self.from_server { 1 } else { 0 });
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let text = buf.read_string()?;
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let from_server = buf.get_u8() != 0;

        Ok(Self { text, from_server })
    }
}

impl FilterTextPacket {
    /// Create a client request to filter text
    pub fn request(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            from_server: false,
        }
    }

    /// Create a server response with filtered text
    pub fn response(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            from_server: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filter_text_roundtrip() {
        let original = FilterTextPacket::request("Hello world!");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 422).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = FilterTextPacket::deserialize(&mut read_buf, 422).unwrap();

        assert_eq!(decoded.text, "Hello world!");
        assert!(!decoded.from_server);
    }

    #[test]
    fn test_filter_text_response() {
        let original = FilterTextPacket::response("Filtered text");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 422).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = FilterTextPacket::deserialize(&mut read_buf, 422).unwrap();

        assert_eq!(decoded.text, "Filtered text");
        assert!(decoded.from_server);
    }
}
