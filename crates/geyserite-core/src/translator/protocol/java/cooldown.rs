//! Java cooldown translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaCooldownTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaCooldownTranslator.java
//!
//! This translator handles item cooldowns (e.g., ender pearl, shield, goat horn).

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Java cooldown packet
#[derive(Debug, Clone)]
pub struct ClientboundCooldownPacket {
    /// The cooldown group identifier (e.g., "minecraft:shield")
    pub cooldown_group: String,
    /// Duration of the cooldown in ticks
    pub cooldown_ticks: i32,
}

/// Translator for Java cooldown packets
pub struct JavaCooldownTranslator;

impl PacketTranslator<ClientboundCooldownPacket> for JavaCooldownTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCooldownPacket) {
        use bedrockrs_proto::v786::packets::PlayerStartItemCooldownPacket;
        use bedrockrs_proto::v786::GamePackets;

        // Determine the Bedrock cooldown category based on the Java cooldown group
        // Only certain items have server-driven cooldowns that Bedrock supports
        let cooldown_category = match packet.cooldown_group.as_str() {
            "minecraft:goat_horn" => Some("goat_horn"),
            "minecraft:shield" => Some("shield"),
            "minecraft:ender_pearl" => Some("ender_pearl"),
            "minecraft:chorus_fruit" => Some("chorus_fruit"),
            _ => None,
        };

        if let Some(category) = cooldown_category {
            // Bedrock uses ticks directly like Java
            let cooldown_packet = PlayerStartItemCooldownPacket {
                item_category: category.to_string(),
                duration_ticks: packet.cooldown_ticks,
            };

            session.queue_upstream_packet(GamePackets::PlayerStartItemCooldown(cooldown_packet));

            tracing::debug!(
                "Item cooldown: {} ({}) for {} ticks",
                packet.cooldown_group,
                category,
                packet.cooldown_ticks
            );
        } else {
            tracing::trace!(
                "Item cooldown: {} for {} ticks (no Bedrock equivalent)",
                packet.cooldown_group,
                packet.cooldown_ticks
            );
        }
    }
}

impl JavaCooldownTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaCooldownTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCooldownPacket {
            cooldown_group: "minecraft:shield".to_string(),
            cooldown_ticks: 100,
        };

        assert_eq!(packet.cooldown_group, "minecraft:shield");
        assert_eq!(packet.cooldown_ticks, 100);
    }
}
