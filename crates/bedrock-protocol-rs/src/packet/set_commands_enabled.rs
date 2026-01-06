//! Set commands enabled packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetCommandsEnabledPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetCommandsEnabledPacket.java
//!
//! Packet ID: 59

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 59
///
/// Sent by the server to enable or disable commands for the client.
/// When disabled, the client cannot execute any commands.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetCommandsEnabledPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 59, internal = true)]
pub struct SetCommandsEnabledPacket {
    /// Whether commands are enabled for the client
    pub commands_enabled: bool,
}

impl SetCommandsEnabledPacket {
    /// Create a new SetCommandsEnabledPacket
    pub fn new(commands_enabled: bool) -> Self {
        Self { commands_enabled }
    }

    /// Create packet with commands enabled
    pub fn enabled() -> Self {
        Self::new(true)
    }

    /// Create packet with commands disabled
    pub fn disabled() -> Self {
        Self::new(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_roundtrip_enabled() {
        let original = SetCommandsEnabledPacket::enabled();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetCommandsEnabledPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.commands_enabled);
    }

    #[test]
    fn test_roundtrip_disabled() {
        let original = SetCommandsEnabledPacket::disabled();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetCommandsEnabledPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(!decoded.commands_enabled);
    }
}
