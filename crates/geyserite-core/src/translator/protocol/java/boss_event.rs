//! Java boss event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaBossEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaBossEventTranslator.java
//!
//! This translator handles boss bar events (add, remove, update).

use crate::session::cache::BossBar;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

// Re-export protocol packet and types for java_handler
pub use geyserite_protocol_java::packets::clientbound::{
    BossBarColor, BossBarDivision, BossEventAction, ClientboundBossEventPacket,
};

/// Translator for Java boss event packets
pub struct JavaBossEventTranslator;

impl PacketTranslator<ClientboundBossEventPacket> for JavaBossEventTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundBossEventPacket) {
        match packet.action {
            BossEventAction::Add => {
                // Generate a new entity ID for this boss bar
                let entity_id = session.entity_cache().read().next_entity_id();

                let title = packet.title.unwrap_or_default();
                let health = packet.health.unwrap_or(1.0);
                let color = packet.color.unwrap_or(0);
                let overlay = packet.overlay.unwrap_or(1);
                let flags = packet.flags.unwrap_or(0);
                let darken_sky = if flags & 0x1 != 0 { 1 } else { 0 };

                let boss_bar = BossBar::new(
                    entity_id,
                    title,
                    health,
                    color,
                    overlay,
                    darken_sky,
                );

                // Add the boss bar to the cache
                boss_bar.add(session);

                // Store in the boss bar cache (need to add this to entity cache or session)
                // For now, store in a separate cache
                session.boss_bar_cache().write().add(packet.uuid, boss_bar);
            }
            BossEventAction::Remove => {
                // Get and remove the boss bar
                if let Some(boss_bar) = session.boss_bar_cache().write().remove(&packet.uuid) {
                    boss_bar.remove(session);
                }
            }
            BossEventAction::UpdateHealth => {
                let health = packet.health.unwrap_or(1.0);
                let cache = session.boss_bar_cache();
                if let Some(mut boss_bar) = cache.read().get(&packet.uuid) {
                    boss_bar.update_health(health, session);
                    cache.write().add(packet.uuid, boss_bar);
                }
            }
            BossEventAction::UpdateTitle => {
                let title = packet.title.unwrap_or_default();
                let cache = session.boss_bar_cache();
                if let Some(mut boss_bar) = cache.read().get(&packet.uuid) {
                    boss_bar.update_title(title, session);
                    cache.write().add(packet.uuid, boss_bar);
                }
            }
            BossEventAction::UpdateStyle => {
                let color = packet.color.unwrap_or(0);
                let cache = session.boss_bar_cache();
                if let Some(mut boss_bar) = cache.read().get(&packet.uuid) {
                    boss_bar.update_color(color, session);
                    cache.write().add(packet.uuid, boss_bar);
                }
            }
            BossEventAction::UpdateFlags => {
                let flags = packet.flags.unwrap_or(0);
                let cache = session.boss_bar_cache();
                if let Some(mut boss_bar) = cache.read().get(&packet.uuid) {
                    boss_bar.update_flags(flags, session);
                    cache.write().add(packet.uuid, boss_bar);
                }
                tracing::trace!(
                    "Boss bar flag update for {}: flags={}",
                    crate::privacy::runtime_detail(&packet.uuid),
                    flags
                );
            }
        }
    }
}

impl JavaBossEventTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaBossEventTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn test_action_from_ordinal() {
        assert_eq!(BossEventAction::from_ordinal(0), Some(BossEventAction::Add));
        assert_eq!(BossEventAction::from_ordinal(1), Some(BossEventAction::Remove));
        assert_eq!(BossEventAction::from_ordinal(2), Some(BossEventAction::UpdateHealth));
        assert_eq!(BossEventAction::from_ordinal(10), None);
    }

    #[test]
    fn test_color_from_ordinal() {
        assert_eq!(BossBarColor::from_ordinal(0), BossBarColor::Pink);
        assert_eq!(BossBarColor::from_ordinal(6), BossBarColor::White);
        assert_eq!(BossBarColor::from_ordinal(100), BossBarColor::Pink); // Default
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundBossEventPacket {
            uuid: Uuid::new_v4(),
            action: BossEventAction::Add,
            title: Some("Ender Dragon".to_string()),
            health: Some(1.0),
            color: Some(5), // Purple
            overlay: Some(1),
            flags: Some(0x1), // Darken sky
        };

        assert_eq!(packet.action, BossEventAction::Add);
        assert_eq!(packet.health, Some(1.0));
    }
}
