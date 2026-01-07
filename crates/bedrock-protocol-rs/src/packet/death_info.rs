//! Death info packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/DeathInfoPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/DeathInfoPacket.java
//!
//! Packet ID: 189
//!
//! Sent when a player dies to show the death screen with cause information.

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 189
///
/// Sent by the server when a player dies to show the death screen with
/// information about the cause of death.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/DeathInfoPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 189, internal = true)]
pub struct DeathInfoPacket {
    /// The name of the attack/cause that killed the player
    /// e.g., "death.attack.mob", "death.attack.player"
    pub cause_attack_name: String,

    /// Additional message parameters for the death message
    /// Can contain entity names, player names, etc.
    pub message_list: Vec<String>,
}

impl DeathInfoPacket {
    /// Create a new death info packet with the given cause
    pub fn new(cause: impl Into<String>) -> Self {
        Self {
            cause_attack_name: cause.into(),
            message_list: Vec::new(),
        }
    }

    /// Create a new death info packet with cause and message parameters
    pub fn with_messages(cause: impl Into<String>, messages: Vec<String>) -> Self {
        Self {
            cause_attack_name: cause.into(),
            message_list: messages,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;
    use bytes::BytesMut;

    #[test]
    fn test_roundtrip() {
        let original = DeathInfoPacket {
            cause_attack_name: "death.attack.player".to_string(),
            message_list: vec!["Steve".to_string(), "Diamond Sword".to_string()],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 534).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DeathInfoPacket::deserialize(&mut read_buf, 534).unwrap();

        assert_eq!(decoded.cause_attack_name, "death.attack.player");
        assert_eq!(decoded.message_list.len(), 2);
        assert_eq!(decoded.message_list[0], "Steve");
        assert_eq!(decoded.message_list[1], "Diamond Sword");
    }

    #[test]
    fn test_empty_message_list() {
        let original = DeathInfoPacket::new("death.attack.void");

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 534).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = DeathInfoPacket::deserialize(&mut read_buf, 534).unwrap();

        assert_eq!(decoded.cause_attack_name, "death.attack.void");
        assert!(decoded.message_list.is_empty());
    }
}
