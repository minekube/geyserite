//! Script custom event packet
//!
//! Used for custom script events between client and server.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ScriptCustomEventPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ScriptCustomEventPacket.java
//!
//! Packet ID: 117
//!
//! @deprecated since v594

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 117
///
/// Custom script event for Education Edition and scripting API.
/// Contains an event name and JSON data payload.
///
/// @deprecated since v594
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ScriptCustomEventPacket.java
#[derive(Debug, Clone, Default)]
pub struct ScriptCustomEventPacket {
    /// Name of the custom event
    pub event_name: String,

    /// JSON data payload
    pub data: String,
}

impl BedrockPacket for ScriptCustomEventPacket {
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

impl VersionedPacket for ScriptCustomEventPacket {
    fn packet_id() -> u32 {
        117
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_string(&self.event_name);
        buf.write_string(&self.data);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let event_name = buf.read_string()?;
        let data = buf.read_string()?;

        Ok(Self { event_name, data })
    }
}

impl ScriptCustomEventPacket {
    /// Create a new script custom event packet
    pub fn new(event_name: impl Into<String>, data: impl Into<String>) -> Self {
        Self {
            event_name: event_name.into(),
            data: data.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_script_custom_event_roundtrip() {
        let original = ScriptCustomEventPacket::new(
            "my_custom_event",
            r#"{"key": "value", "number": 42}"#,
        );

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ScriptCustomEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.event_name, "my_custom_event");
        assert_eq!(decoded.data, r#"{"key": "value", "number": 42}"#);
    }

    #[test]
    fn test_empty_event() {
        let original = ScriptCustomEventPacket::new("", "");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ScriptCustomEventPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.event_name, "");
        assert_eq!(decoded.data, "");
    }
}
