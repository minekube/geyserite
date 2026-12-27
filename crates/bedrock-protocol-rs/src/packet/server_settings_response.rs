//! Server settings response packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerSettingsResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ServerSettingsResponsePacket.java
//!
//! Packet ID: 103

use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};
use bytes::{Bytes, BytesMut};

/// Packet ID: 103
///
/// Sent by the server in response to ServerSettingsRequestPacket.
/// Contains a custom form JSON for the server settings UI.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ServerSettingsResponsePacket.java
#[derive(Debug, Clone, Default)]
pub struct ServerSettingsResponsePacket {
    /// The form ID for tracking responses
    pub form_id: u32,
    /// The form data as JSON string
    pub form_data: String,
}

impl ServerSettingsResponsePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 103;

    /// Create a new ServerSettingsResponsePacket
    pub fn new(form_id: u32, form_data: String) -> Self {
        Self { form_id, form_data }
    }
}

impl VersionedPacket for ServerSettingsResponsePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.form_id);
        buf.write_string(&self.form_data);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let form_id = buf.read_unsigned_var_int()?;
        let form_data = buf.read_string()?;
        Ok(Self { form_id, form_data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let form_json = r#"{"type":"custom_form","title":"Settings"}"#.to_string();
        let original = ServerSettingsResponsePacket::new(123, form_json.clone());

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerSettingsResponsePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.form_id, 123);
        assert_eq!(decoded.form_data, form_json);
    }

    #[test]
    fn test_empty_form() {
        let original = ServerSettingsResponsePacket::new(0, String::new());

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ServerSettingsResponsePacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.form_id, 0);
        assert_eq!(decoded.form_data, "");
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(ServerSettingsResponsePacket::packet_id(), 103);
        assert_eq!(ServerSettingsResponsePacket::PACKET_ID, 103);
    }
}
