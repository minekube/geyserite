//! Java cooldown translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/level/JavaCooldownTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/level/JavaCooldownTranslator.java
//!
//! This translator handles item cooldowns (e.g., ender pearl, shield, goat horn).

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet for java_handler
pub use geyserite_protocol_java::packets::ClientboundCooldownPacket;

/// Translator for Java cooldown packets
pub struct JavaCooldownTranslator;

impl PacketTranslator<ClientboundCooldownPacket> for JavaCooldownTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCooldownPacket) {
        use bedrock_protocol_rs::packet::PlayerStartItemCooldownPacket;

        // Bedrock accepts custom cooldown category strings. Vanilla goat horns and shields use
        // their short built-in categories; every other group is forwarded unchanged.
        let cooldown_category = cooldown_category(&packet.cooldown_group);

        let bedrock_ticks = bedrock_cooldown_ticks(
            packet.cooldown_ticks,
            session.milliseconds_per_tick(),
        );
        let cooldown_packet =
            PlayerStartItemCooldownPacket::new(cooldown_category.to_string(), bedrock_ticks);
        session.send_packet(&cooldown_packet);

        session.world_cache().set_cooldown(
            packet.cooldown_group.clone(),
            packet.cooldown_ticks,
            session.ticks(),
        );

        tracing::debug!(
            "Item cooldown: {} ({}) for {} Java ticks / {} Bedrock ticks",
            packet.cooldown_group,
            cooldown_category,
            packet.cooldown_ticks,
            bedrock_ticks
        );
    }
}

fn cooldown_category(group: &str) -> &str {
    match group {
        "minecraft:goat_horn" => "goat_horn",
        "minecraft:shield" => "shield",
        group => group,
    }
}

fn bedrock_cooldown_ticks(java_ticks: i32, milliseconds_per_tick: f32) -> i32 {
    (java_ticks as f32 * (milliseconds_per_tick / 50.0)).round() as i32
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

    #[test]
    fn test_only_vanilla_built_in_categories_are_shortened() {
        assert_eq!(cooldown_category("minecraft:goat_horn"), "goat_horn");
        assert_eq!(cooldown_category("minecraft:shield"), "shield");
        assert_eq!(
            cooldown_category("example:shared_cooldown"),
            "example:shared_cooldown"
        );
        assert_eq!(
            cooldown_category("minecraft:ender_pearl"),
            "minecraft:ender_pearl"
        );
    }

    #[test]
    fn test_cooldown_duration_tracks_server_tick_rate() {
        assert_eq!(bedrock_cooldown_ticks(20, 50.0), 20);
        assert_eq!(bedrock_cooldown_ticks(20, 25.0), 10);
        assert_eq!(bedrock_cooldown_ticks(3, 25.0), 2);
    }
}
