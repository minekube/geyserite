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
        use bedrockrs_proto::v786::enums::BossEventUpdateType;
        use bedrockrs_proto::v786::packets::BossEventPacket;
        use bedrockrs_proto::v786::types::ActorUniqueID;
        use bedrockrs_proto::v786::GamePackets;

        let packet = BossEventPacket {
            target_actor_id: ActorUniqueID(self.entity_id),
            event_type: BossEventUpdateType::Add {
                name: self.title.clone(),
                filtered_name: String::new(),
                health_percent: self.health,
                darken_screen: self.darken_sky as u16,
                color: self.color as u32,
                overlay: self.overlay as u32,
            },
        };

        session.queue_upstream_packet(GamePackets::BossEvent(packet));
    }

    /// Update the title
    pub fn update_title(&mut self, title: String, session: &GeyserSession) {
        self.title = title.clone();

        use bedrockrs_proto::v786::enums::BossEventUpdateType;
        use bedrockrs_proto::v786::packets::BossEventPacket;
        use bedrockrs_proto::v786::types::ActorUniqueID;
        use bedrockrs_proto::v786::GamePackets;

        let packet = BossEventPacket {
            target_actor_id: ActorUniqueID(self.entity_id),
            event_type: BossEventUpdateType::UpdateName { name: title },
        };

        session.queue_upstream_packet(GamePackets::BossEvent(packet));
    }

    /// Update the health percentage
    pub fn update_health(&mut self, health: f32, session: &GeyserSession) {
        self.health = health;

        use bedrockrs_proto::v786::enums::BossEventUpdateType;
        use bedrockrs_proto::v786::packets::BossEventPacket;
        use bedrockrs_proto::v786::types::ActorUniqueID;
        use bedrockrs_proto::v786::GamePackets;

        let packet = BossEventPacket {
            target_actor_id: ActorUniqueID(self.entity_id),
            event_type: BossEventUpdateType::UpdatePercent {
                health_percent: health,
            },
        };

        session.queue_upstream_packet(GamePackets::BossEvent(packet));
    }

    /// Update the color
    pub fn update_color(&mut self, color: i32, session: &GeyserSession) {
        self.color = color;

        use bedrockrs_proto::v786::enums::BossEventUpdateType;
        use bedrockrs_proto::v786::packets::BossEventPacket;
        use bedrockrs_proto::v786::types::ActorUniqueID;
        use bedrockrs_proto::v786::GamePackets;

        let packet = BossEventPacket {
            target_actor_id: ActorUniqueID(self.entity_id),
            event_type: BossEventUpdateType::UpdateStyle {
                color: color as u32,
                overlay: self.overlay as u32,
            },
        };

        session.queue_upstream_packet(GamePackets::BossEvent(packet));
    }

    /// Remove the boss bar
    pub fn remove(&self, session: &GeyserSession) {
        use bedrockrs_proto::v786::enums::BossEventUpdateType;
        use bedrockrs_proto::v786::packets::BossEventPacket;
        use bedrockrs_proto::v786::types::ActorUniqueID;
        use bedrockrs_proto::v786::GamePackets;

        let packet = BossEventPacket {
            target_actor_id: ActorUniqueID(self.entity_id),
            event_type: BossEventUpdateType::Remove,
        };

        session.queue_upstream_packet(GamePackets::BossEvent(packet));
        self.remove_boss_entity(session);
    }

    /// Add the fake entity for the boss bar
    ///
    /// Bedrock still needs an entity to display boss bars,
    /// just like Java 1.8. We use an invisible creeper.
    pub(crate) fn add_boss_entity(&self, session: &GeyserSession) {
        use bedrockrs_proto::v786::packets::AddActorPacket;
        use bedrockrs_proto::v786::types::{ActorRuntimeID, ActorUniqueID, PropertySyncData};
        use bedrockrs_proto::v786::GamePackets;

        // Get player position and spawn the fake entity below them
        let player_pos = session.player_entity().base().position();

        let packet = AddActorPacket {
            target_actor_id: ActorUniqueID(self.entity_id),
            target_runtime_id: ActorRuntimeID(self.entity_id),
            actor_type: "minecraft:creeper".to_string(),
            // Spawn far below player to make entity invisible
            position: vek::Vec3::new(player_pos.x, player_pos.y - 10.0, player_pos.z),
            velocity: vek::Vec3::zero(),
            rotation: vek::Vec2::zero(),
            y_head_rotation: 0.0,
            y_body_rotation: 0.0,
            attributes: vec![],
            // TODO: Add scale=0 metadata to make truly invisible if needed
            actor_data: vec![],
            synced_properties: PropertySyncData {
                int_entries_list: vec![],
                float_entries_list: vec![],
            },
            actor_links: vec![],
        };

        session.queue_upstream_packet(GamePackets::AddActor(packet));
    }

    /// Remove the fake entity
    fn remove_boss_entity(&self, session: &GeyserSession) {
        use bedrockrs_proto::v786::packets::RemoveActorPacket;
        use bedrockrs_proto::v786::types::ActorUniqueID;
        use bedrockrs_proto::v786::GamePackets;

        let packet = RemoveActorPacket {
            target_actor_id: ActorUniqueID(self.entity_id),
        };

        session.queue_upstream_packet(GamePackets::RemoveActor(packet));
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
