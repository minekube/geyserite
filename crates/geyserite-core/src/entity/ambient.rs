//! Ambient entity - passive mobs that cannot be leashed
//!
//! Ported from: org/geysermc/geyser/entity/type/living/AmbientEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/AmbientEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/BatEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/BatEntity.java
//!
//! Ambient entities are passive mobs like bats and allays that cannot be leashed.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::{Leashable, MobEntity};

/// Ambient entity base class
///
/// Ambient mobs are passive entities like bats that cannot be leashed.
pub struct AmbientEntity {
    /// The mob entity this ambient entity wraps
    mob: MobEntity,
}

impl AmbientEntity {
    /// Create a new ambient entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            mob: MobEntity::new(geyser_id, entity_type),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            mob: MobEntity::with_position(geyser_id, entity_type, position),
        }
    }

    /// Get the mob entity base
    pub fn mob(&self) -> &MobEntity {
        &self.mob
    }

    /// Get mutable mob entity base
    pub fn mob_mut(&mut self) -> &mut MobEntity {
        &mut self.mob
    }
}

impl Leashable for AmbientEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }

    /// Ambient entities cannot be leashed
    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for AmbientEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.mob.bedrock_entity_type()
    }
}

/// Bat entity
///
/// Ported from: org/geysermc/geyser/entity/type/living/BatEntity.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/BatEntity.java
///
/// Bats are ambient mobs that hang from ceilings when resting.
pub struct BatEntity {
    /// Base ambient entity
    ambient: AmbientEntity,
}

impl BatEntity {
    /// Create a new bat entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            ambient: AmbientEntity::new(geyser_id, "minecraft:bat"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            ambient: AmbientEntity::with_position(geyser_id, "minecraft:bat", position),
        }
    }

    /// Set bat flags from Java metadata
    ///
    /// Java bat flags byte:
    /// - Bit 0: Is resting (hanging from ceiling)
    pub fn set_bat_flags(&self, flags: u8) {
        let resting = (flags & 0x01) == 0x01;
        self.ambient.mob.base().set_flag(EntityFlag::Resting, resting);
    }

    /// Check if the bat is resting
    pub fn is_resting(&self) -> bool {
        self.ambient.mob.base().get_flag(EntityFlag::Resting)
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.ambient.mob.base().build_entity_data()
    }
}

impl Leashable for BatEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.ambient.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.ambient.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for BatEntity {
    fn base(&self) -> &EntityBase {
        self.ambient.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:bat"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ambient_creation() {
        let ambient = AmbientEntity::new(123, "minecraft:bat");
        assert_eq!(ambient.geyser_id(), 123);
        assert!(!ambient.can_be_leashed());
    }

    #[test]
    fn test_bat_creation() {
        let bat = BatEntity::new(456);
        assert_eq!(bat.geyser_id(), 456);
        assert_eq!(bat.bedrock_entity_type(), "minecraft:bat");
        assert!(!bat.can_be_leashed());
        assert!(!bat.is_resting());
    }

    #[test]
    fn test_bat_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let bat = BatEntity::with_position(789, pos);
        assert_eq!(bat.position().x, 100.0);
        assert_eq!(bat.position().y, 64.0);
        assert_eq!(bat.position().z, -50.0);
    }

    #[test]
    fn test_bat_resting_flag() {
        let bat = BatEntity::new(1);
        assert!(!bat.is_resting());

        // Set resting flag
        bat.set_bat_flags(0x01);
        assert!(bat.is_resting());

        // Clear resting flag
        bat.set_bat_flags(0x00);
        assert!(!bat.is_resting());
    }
}
