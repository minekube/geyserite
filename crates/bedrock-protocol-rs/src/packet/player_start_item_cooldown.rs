//! Player start item cooldown packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerStartItemCooldownPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerStartItemCooldownPacket.java
//!
//! Packet ID: 176

use bedrock_protocol_macros::BedrockPacket;

/// Packet ID: 176
///
/// Sent by the server to start an item cooldown on the client.
/// Used for items like ender pearls, shields, goat horns, etc.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerStartItemCooldownPacket.java
#[derive(BedrockPacket, Debug, Clone, Default)]
#[packet(id = 176, internal = true)]
pub struct PlayerStartItemCooldownPacket {
    /// The category of item to start cooldown for (e.g., "goat_horn", "shield", "ender_pearl")
    pub item_category: String,
    /// Duration of the cooldown in ticks
    pub cooldown_duration: i32,
}

impl PlayerStartItemCooldownPacket {
    /// Create a new PlayerStartItemCooldownPacket
    pub fn new(item_category: String, cooldown_duration: i32) -> Self {
        Self {
            item_category,
            cooldown_duration,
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
        let original = PlayerStartItemCooldownPacket::new("goat_horn".to_string(), 100);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 486).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerStartItemCooldownPacket::deserialize(&mut read_buf, 486).unwrap();

        assert_eq!(decoded.item_category, "goat_horn");
        assert_eq!(decoded.cooldown_duration, 100);
    }

    #[test]
    fn test_various_categories() {
        for category in ["goat_horn", "shield", "ender_pearl", "chorus_fruit"] {
            let original = PlayerStartItemCooldownPacket::new(category.to_string(), 60);

            let mut buf = BytesMut::new();
            original.serialize(&mut buf, 486).unwrap();

            let mut read_buf = buf.freeze();
            let decoded = PlayerStartItemCooldownPacket::deserialize(&mut read_buf, 486).unwrap();

            assert_eq!(decoded.item_category, category);
            assert_eq!(decoded.cooldown_duration, 60);
        }
    }
}
