//! Wither skull entity
//!
//! Ported from: org/geysermc/geyser/entity/type/WitherSkullEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/WitherSkullEntity.java
//!
//! Represents the skulls fired by Withers.

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, Vec3f};
use super::definitions::JavaEntityType;
use super::fireball::FireballEntity;
use super::throwable::Tickable;
use crate::session::GeyserSession;

/// Wither skull entity
///
/// Wither skulls can be either normal (blue) or dangerous/charged (black).
/// In Bedrock, these are entirely different entity types, but in Java
/// they're the same entity with a metadata flag.
pub struct WitherSkullEntity {
    /// Inner fireball entity for physics
    inner: FireballEntity,

    /// Whether this is a dangerous (charged) skull
    is_charged: RwLock<bool>,
}

impl WitherSkullEntity {
    /// Create a new wither skull entity
    pub fn new(geyser_id: u64, motion: Vec3f) -> Self {
        let mut inner = FireballEntity::new(geyser_id, JavaEntityType::WitherSkull, motion);
        // Wither skulls only advance 1 tick ahead
        inner.set_future_ticks(1);

        Self {
            inner,
            is_charged: RwLock::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f, motion: Vec3f) -> Self {
        let entity = Self::new(geyser_id, motion);
        entity.inner.base().set_position(position);
        entity
    }

    /// Check if this skull is charged (dangerous)
    pub fn is_charged(&self) -> bool {
        *self.is_charged.read()
    }

    /// Set whether this skull is dangerous (charged)
    ///
    /// Based on Java's setDangerous(BooleanEntityMetadata).
    /// Returns true if the entity type changed and needs respawn.
    pub fn set_dangerous(&self, dangerous: bool) -> bool {
        let mut is_charged = self.is_charged.write();
        if dangerous != *is_charged {
            *is_charged = dangerous;
            // In Bedrock, dangerous skulls are an entirely new entity type
            // The caller needs to despawn and respawn the entity
            true
        } else {
            false
        }
    }

    /// Get drag multiplier
    ///
    /// Charged skulls have different drag (0.73 vs standard).
    pub fn get_drag(&self) -> f32 {
        if *self.is_charged.read() {
            0.73
        } else {
            0.95
        }
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.inner.base().build_entity_data()
    }
}

impl Tickable for WitherSkullEntity {
    fn tick(&self, session: &GeyserSession) {
        Tickable::tick(&self.inner, session);
    }
}

impl Entity for WitherSkullEntity {
    fn base(&self) -> &EntityBase {
        self.inner.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        if *self.is_charged.read() {
            "minecraft:wither_skull_dangerous"
        } else {
            "minecraft:wither_skull"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wither_skull_creation() {
        let motion = Vec3f::new(1.0, 0.0, 0.0);
        let skull = WitherSkullEntity::new(123, motion);
        assert_eq!(skull.geyser_id(), 123);
        assert_eq!(skull.bedrock_entity_type(), "minecraft:wither_skull");
        assert!(!skull.is_charged());
    }

    #[test]
    fn test_wither_skull_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let motion = Vec3f::new(0.0, 1.0, 0.0);
        let skull = WitherSkullEntity::with_position(456, pos, motion);
        assert_eq!(skull.position().x, 100.0);
        assert_eq!(skull.position().y, 64.0);
        assert_eq!(skull.position().z, -50.0);
    }

    #[test]
    fn test_set_dangerous() {
        let motion = Vec3f::zero();
        let skull = WitherSkullEntity::new(1, motion);

        assert_eq!(skull.bedrock_entity_type(), "minecraft:wither_skull");
        assert!(!skull.is_charged());
        assert_eq!(skull.get_drag(), 0.95);

        // Set to dangerous
        let changed = skull.set_dangerous(true);
        assert!(changed);
        assert!(skull.is_charged());
        assert_eq!(
            skull.bedrock_entity_type(),
            "minecraft:wither_skull_dangerous"
        );
        assert!((skull.get_drag() - 0.73).abs() < 0.001);

        // Setting same value shouldn't trigger change
        let changed = skull.set_dangerous(true);
        assert!(!changed);

        // Set back to normal
        let changed = skull.set_dangerous(false);
        assert!(changed);
        assert!(!skull.is_charged());
        assert_eq!(skull.bedrock_entity_type(), "minecraft:wither_skull");
    }
}
