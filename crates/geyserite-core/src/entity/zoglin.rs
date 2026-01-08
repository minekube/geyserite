//! Zoglin entity - zombified hoglin
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ZoglinEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/ZoglinEntity.java
//!
//! Zoglins are zombified hoglins, created when a hoglin enters the Overworld or End.

use std::sync::atomic::{AtomicBool, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for target entity ID
const ENTITY_DATA_TARGET_EID: u32 = 5; // EntityDataTypes.TARGET_EID

/// Entity data type ID for scale
const ENTITY_DATA_SCALE: u32 = 38; // EntityDataTypes.SCALE

/// Zoglin entity
///
/// Zoglins are undead hostile mobs that result from hoglins being in the wrong dimension.
pub struct ZoglinEntity {
    /// The monster entity this zoglin wraps
    monster: MonsterEntity,
    /// Whether the zoglin is a baby
    is_baby: AtomicBool,
}

impl ZoglinEntity {
    /// Create a new zoglin entity
    pub fn new(geyser_id: u64, player_geyser_id: u64) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:zoglin"),
            is_baby: AtomicBool::new(false),
        };
        entity.init_zoglin(player_geyser_id);
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, player_geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:zoglin", position),
            is_baby: AtomicBool::new(false),
        };
        entity.init_zoglin(player_geyser_id);
        entity
    }

    /// Initialize zoglin metadata
    fn init_zoglin(&mut self, player_geyser_id: u64) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Set target to player for attack animation
        self.monster.base().set_entity_data(
            ENTITY_DATA_TARGET_EID,
            EntityDataValue::Long(player_geyser_id as i64),
        );
    }

    /// Set whether this is a baby zoglin
    ///
    /// Based on Java's setBaby(BooleanEntityMetadata).
    pub fn set_baby(&self, is_baby: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let was_baby = self.is_baby.swap(is_baby, Ordering::Relaxed);
        if is_baby != was_baby {
            let scale = if is_baby { 0.55 } else { 1.0 };
            self.monster.base().set_entity_data(
                ENTITY_DATA_SCALE,
                EntityDataValue::Float(scale),
            );
            self.monster.base().set_flag(EntityFlag::Baby, is_baby);
        }
    }

    /// Check if this is a baby zoglin
    pub fn is_baby(&self) -> bool {
        self.is_baby.load(Ordering::Relaxed)
    }

    /// Get bounding box height accounting for baby scale
    pub fn bounding_box_height(&self, base_height: f32) -> f32 {
        let scale = if self.is_baby() { 0.55 } else { 1.0 };
        scale * base_height
    }

    /// Whether this zoglin can be leashed (always true)
    pub fn can_be_leashed(&self) -> bool {
        true
    }

    /// Check if this is an enemy (always true for zoglin)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Whether this entity uses arm swing attack animation
    pub fn use_arm_swing_attack(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for ZoglinEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        true
    }
}

impl Entity for ZoglinEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:zoglin"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_zoglin_creation() {
        let zoglin = ZoglinEntity::new(123, 1);
        assert_eq!(zoglin.geyser_id(), 123);
        assert_eq!(zoglin.bedrock_entity_type(), "minecraft:zoglin");
        assert!(zoglin.is_enemy());
        assert!(zoglin.can_be_leashed());
        assert!(zoglin.use_arm_swing_attack());
        assert!(!zoglin.is_baby());
    }

    #[test]
    fn test_zoglin_baby() {
        let zoglin = ZoglinEntity::new(1, 999);

        zoglin.set_baby(true);
        assert!(zoglin.is_baby());

        let data = zoglin.build_entity_data();
        if let Some(EntityDataValue::Float(scale)) = data.entries.get(&ENTITY_DATA_SCALE) {
            assert!((*scale - 0.55).abs() < 0.001, "Expected scale ~0.55, got {}", scale);
        }

        // Check bounding box height
        assert!((zoglin.bounding_box_height(1.4) - 0.77).abs() < 0.01);
    }

    #[test]
    fn test_zoglin_target() {
        let player_id = 999;
        let zoglin = ZoglinEntity::new(1, player_id);

        let data = zoglin.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_TARGET_EID),
            Some(EntityDataValue::Long(999))
        ));
    }

    #[test]
    fn test_zoglin_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let zoglin = ZoglinEntity::with_position(333, 1, pos);
        assert_eq!(zoglin.position().x, 100.0);
        assert_eq!(zoglin.position().y, 64.0);
        assert_eq!(zoglin.position().z, -50.0);
    }
}
