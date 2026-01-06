//! Java boss event translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaBossEventTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaBossEventTranslator.java
//!
//! This translator handles boss bar events (add, remove, update).

use crate::session::cache::BossBar;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use uuid::Uuid;

/// Boss event action types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BossEventAction {
    Add,
    Remove,
    UpdateHealth,
    UpdateTitle,
    UpdateStyle,
    UpdateFlags,
}

impl BossEventAction {
    /// Convert from Java ordinal
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Add),
            1 => Some(Self::Remove),
            2 => Some(Self::UpdateHealth),
            3 => Some(Self::UpdateTitle),
            4 => Some(Self::UpdateStyle),
            5 => Some(Self::UpdateFlags),
            _ => None,
        }
    }
}

/// Boss bar color
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BossBarColor {
    Pink = 0,
    Blue = 1,
    Red = 2,
    Green = 3,
    Yellow = 4,
    Purple = 5,
    White = 6,
}

impl BossBarColor {
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Pink,
            1 => Self::Blue,
            2 => Self::Red,
            3 => Self::Green,
            4 => Self::Yellow,
            5 => Self::Purple,
            6 => Self::White,
            _ => Self::Pink,
        }
    }
}

/// Java boss event packet
#[derive(Debug, Clone)]
pub struct ClientboundBossEventPacket {
    /// Boss bar UUID
    pub uuid: Uuid,
    /// Action type
    pub action: BossEventAction,
    /// Title (for ADD and UPDATE_TITLE)
    pub title: Option<String>,
    /// Health percentage 0.0-1.0 (for ADD and UPDATE_HEALTH)
    pub health: Option<f32>,
    /// Color (for ADD and UPDATE_STYLE)
    pub color: Option<i32>,
    /// Overlay/division (for ADD and UPDATE_STYLE)
    pub overlay: Option<i32>,
    /// Flags (for ADD and UPDATE_FLAGS) - darken sky, play music, create fog
    pub flags: Option<u8>,
}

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
                // TODO: Handle flag updates (darken sky, play music, create fog)
                // For now, we don't handle these as they're not commonly used
                tracing::trace!("Boss bar flag update for {:?}: {:?}", packet.uuid, packet.flags);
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
