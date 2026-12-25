//! Boss bar cache
//!
//! Ported from: org/geysermc/geyser/session/cache/BossBar.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/session/cache/BossBar.java
//!
//! Bedrock needs an entity to display boss bars (like pre-1.9 Java).
//! We spawn an invisible creeper entity for each boss bar.

use parking_lot::RwLock;
use std::collections::HashMap;
use uuid::Uuid;

use crate::session::GeyserSession;
use crate::translator::text::convert_message;

/// Convert a Java boss-bar component and escape Bedrock's two formatting passes.
///
/// Matches Java's `BossBar.add` and `BossBar.updateTitle`: a literal percent needs four percent
/// signs because the title is interpreted twice by the Bedrock client.
fn boss_bar_title(title: &str, locale: &str) -> String {
    let message = convert_message(title, locale).replace('%', "%%%%");

    // Java's String.length()/substring() measure UTF-16 code units, not Unicode scalar values.
    // Keep the Bedrock title at Java's 256-unit limit, reserving three units for the ellipsis.
    if message.encode_utf16().count() > 256 {
        tracing::debug!("Bossbar with a length higher than 256! Limiting length.");
        let mut truncated = String::new();
        let mut utf16_units = 0;
        for character in message.chars() {
            let character_units = character.len_utf16();
            if utf16_units + character_units > 253 {
                break;
            }
            truncated.push(character);
            utf16_units += character_units;
        }
        truncated.push_str("...");
        return truncated;
    }

    message
}

/// A boss bar instance
#[derive(Debug, Clone)]
pub struct BossBar {
    /// The entity ID for this boss bar (used for the fake entity)
    pub entity_id: u64,
    /// Title of the boss bar
    pub title: String,
    /// Health percentage (0.0 - 1.0)
    pub health: f32,
    /// Color ordinal
    pub color: i32,
    /// Overlay type
    pub overlay: i32,
    /// Whether to darken the sky
    pub darken_sky: i32,
}

impl BossBar {
    /// Create a new boss bar
    pub fn new(
        entity_id: u64,
        title: String,
        health: f32,
        color: i32,
        overlay: i32,
        darken_sky: i32,
    ) -> Self {
        Self {
            entity_id,
            title,
            health,
            color,
            overlay,
            darken_sky,
        }
    }

    /// Add the boss bar (spawn fake entity + create bar)
    pub fn add(&self, session: &GeyserSession) {
        self.add_boss_entity(session);
        self.update_boss_bar(session);
    }

    /// Update the boss bar display
    pub fn update_boss_bar(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::{BossEventAction, BossEventPacket};

        let title = boss_bar_title(&self.title, &session.locale());
        let packet = BossEventPacket {
            boss_unique_entity_id: self.entity_id as i64,
            action: BossEventAction::Create,
            player_unique_entity_id: 0,
            title,
            filtered_title: String::new(),
            health_percentage: self.health,
            darken_sky: self.darken_sky as i16,
            color: self.color as u32,
            overlay: self.overlay as u32,
        };

        session.send_packet(&packet);
    }

    /// Update the title
    pub fn update_title(&mut self, title: String, session: &GeyserSession) {
        self.title = title.clone();

        use bedrock_protocol_rs::packet::BossEventPacket;

        let title = boss_bar_title(&title, &session.locale());
        let packet = BossEventPacket::update_name(self.entity_id as i64, &title);

        session.send_packet(&packet);
    }

    /// Update the health percentage
    pub fn update_health(&mut self, health: f32, session: &GeyserSession) {
        self.health = health;

        use bedrock_protocol_rs::packet::BossEventPacket;

        let packet = BossEventPacket::update_percentage(self.entity_id as i64, health);

        session.send_packet(&packet);
    }

    /// Update the color
    pub fn update_color(&mut self, color: i32, session: &GeyserSession) {
        self.color = color;

        use bedrock_protocol_rs::packet::{BossEventAction, BossEventPacket};

        let packet = BossEventPacket {
            boss_unique_entity_id: self.entity_id as i64,
            action: BossEventAction::UpdateStyle,
            player_unique_entity_id: 0,
            title: String::new(),
            filtered_title: String::new(),
            health_percentage: 0.0,
            darken_sky: 0,
            color: color as u32,
            overlay: self.overlay as u32,
        };

        session.send_packet(&packet);
    }

    /// Update the flags (darken sky, play music, create fog)
    ///
    /// Note: Bedrock only supports darken_sky. Play music and create fog
    /// are Java-only features that cannot be translated.
    /// Flags:
    /// - 0x1 = darken sky (supported)
    /// - 0x2 = play music (not supported on Bedrock)
    /// - 0x4 = create fog (not supported on Bedrock)
    pub fn update_flags(&mut self, flags: u8, session: &GeyserSession) {
        let darken_sky = if flags & 0x1 != 0 { 1 } else { 0 };

        // Only update if darken_sky changed
        if self.darken_sky != darken_sky {
            self.darken_sky = darken_sky;

            // Re-send the full boss bar with updated darken_sky
            // Bedrock doesn't have a dedicated "update flags" action,
            // so we need to use UpdateProperties or resend the bar
            use bedrock_protocol_rs::packet::{BossEventAction, BossEventPacket};

            let packet = BossEventPacket {
                boss_unique_entity_id: self.entity_id as i64,
                action: BossEventAction::UpdateProperties,
                player_unique_entity_id: 0,
                title: String::new(),
                filtered_title: String::new(),
                health_percentage: 0.0,
                darken_sky: darken_sky as i16,
                color: self.color as u32,
                overlay: self.overlay as u32,
            };

            session.send_packet(&packet);
        }

        // Log unsupported flags
        if flags & 0x2 != 0 {
            tracing::trace!("Boss bar play music flag ignored (not supported on Bedrock)");
        }
        if flags & 0x4 != 0 {
            tracing::trace!("Boss bar create fog flag ignored (not supported on Bedrock)");
        }
    }

    /// Remove the boss bar
    pub fn remove(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::BossEventPacket;

        let packet = BossEventPacket::remove(self.entity_id as i64);

        session.send_packet(&packet);
        self.remove_boss_entity(session);
    }

    /// Add the fake entity for the boss bar
    ///
    /// Bedrock still needs an entity to display boss bars,
    /// just like Java 1.8. We use an invisible creeper.
    pub(crate) fn add_boss_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::AddEntityPacket;

        // Get player position and spawn the fake entity below them
        let player_pos = session.player_entity().base().position();

        let packet = AddEntityPacket::new(
            self.entity_id as i64,
            self.entity_id,
            "minecraft:creeper",
        )
        .with_position(player_pos.x, player_pos.y - 10.0, player_pos.z);

        session.send_packet(&packet);
    }

    /// Remove the fake entity
    fn remove_boss_entity(&self, session: &GeyserSession) {
        use bedrock_protocol_rs::packet::RemoveEntityPacket;

        let packet = RemoveEntityPacket::new(self.entity_id as i64);

        session.send_packet(&packet);
    }
}

/// Cache for active boss bars
pub struct BossBarCache {
    /// Map of Java UUID to boss bar
    boss_bars: RwLock<HashMap<Uuid, BossBar>>,
}

impl BossBarCache {
    /// Create a new boss bar cache
    pub fn new() -> Self {
        Self {
            boss_bars: RwLock::new(HashMap::new()),
        }
    }

    /// Add a boss bar
    pub fn add(&self, uuid: Uuid, boss_bar: BossBar) {
        self.boss_bars.write().insert(uuid, boss_bar);
    }

    /// Get a boss bar by UUID
    pub fn get(&self, uuid: &Uuid) -> Option<BossBar> {
        self.boss_bars.read().get(uuid).cloned()
    }

    /// Get a mutable reference to a boss bar and update it
    pub fn update<F>(&self, uuid: &Uuid, f: F)
    where
        F: FnOnce(&mut BossBar),
    {
        if let Some(bar) = self.boss_bars.write().get_mut(uuid) {
            f(bar);
        }
    }

    /// Remove a boss bar
    pub fn remove(&self, uuid: &Uuid) -> Option<BossBar> {
        self.boss_bars.write().remove(uuid)
    }

    /// Check if a boss bar exists
    pub fn contains(&self, uuid: &Uuid) -> bool {
        self.boss_bars.read().contains_key(uuid)
    }

    /// Removes all boss bars from the client and the cache
    pub fn remove_all(&self, session: &GeyserSession) {
        for (_, boss_bar) in self.boss_bars.write().drain() {
            boss_bar.remove(session);
        }
    }

    /// Clear all boss bars
    pub fn clear(&self) {
        self.boss_bars.write().clear();
    }

    /// Get all boss bar UUIDs
    pub fn uuids(&self) -> Vec<Uuid> {
        self.boss_bars.read().keys().cloned().collect()
    }

    /// Update all boss bars (resend to client)
    ///
    /// This is called after dimension change or respawn to re-display all boss bars.
    /// Based on Java's EntityCache.updateBossBars()
    pub fn update_all(&self, session: &GeyserSession) {
        let boss_bars = self.boss_bars.read();
        for bar in boss_bars.values() {
            // Re-add the boss bar entity and display
            bar.add_boss_entity(session);
            bar.update_boss_bar(session);
        }
        if !boss_bars.is_empty() {
            tracing::debug!("Updated {} boss bars after respawn/dimension change", boss_bars.len());
        }
    }
}

impl Default for BossBarCache {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_converts_components_and_quadruples_percent_signs() {
        assert_eq!(
            boss_bar_title(r#"{"text":"Boss 50%"}"#, "en_us"),
            "§rBoss 50%%%%"
        );
    }

    #[test]
    fn title_is_limited_to_256_utf16_units() {
        let title = "a".repeat(257);
        let result = boss_bar_title(&title, "en_us");
        assert_eq!(result, format!("§r{}...", "a".repeat(251)));
        assert_eq!(result.encode_utf16().count(), 256);
    }

    #[test]
    fn title_limit_counts_astral_characters_as_two_utf16_units() {
        let title = format!("{}😀😀😀", "a".repeat(250));
        let result = boss_bar_title(&title, "en_us");

        assert_eq!(result, format!("§r{}...", "a".repeat(250)));
        assert_eq!(result.encode_utf16().count(), 255);
    }

    #[test]
    fn test_boss_bar_cache() {
        let cache = BossBarCache::new();
        let uuid = Uuid::new_v4();
        let bar = BossBar::new(123, "Test Boss".to_string(), 1.0, 0, 1, 0);

        cache.add(uuid, bar);
        assert!(cache.contains(&uuid));
        assert_eq!(cache.get(&uuid).unwrap().title, "Test Boss");

        cache.update(&uuid, |b| b.health = 0.5);
        assert_eq!(cache.get(&uuid).unwrap().health, 0.5);

        cache.remove(&uuid);
        assert!(!cache.contains(&uuid));
    }
}
