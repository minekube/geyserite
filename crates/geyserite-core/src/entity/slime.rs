//! Slime and magma cube entities
//!
//! Ported from: org/geysermc/geyser/entity/type/living/SlimeEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/SlimeEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/MagmaCubeEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/MagmaCubeEntity.java
//!
//! Slimes and magma cubes are bouncing hostile mobs that split when killed.

use super::base::{Entity, EntityBase, Vec3f};
use super::mob::{Leashable, MobEntity};

/// Entity data type ID for scale
const ENTITY_DATA_SCALE: u32 = 38; // EntityDataTypes.SCALE

/// Entity data type ID for client event (used for magma cube jump)
const ENTITY_DATA_CLIENT_EVENT: u32 = 71; // EntityDataTypes.CLIENT_EVENT

/// Slime entity
///
/// Slimes are bouncing hostile mobs that split into smaller slimes when killed.
/// Their size determines their scale and attack damage.
pub struct SlimeEntity {
    /// The mob entity this slime wraps
    mob: MobEntity,
}

impl SlimeEntity {
    /// Create a new slime entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            mob: MobEntity::new(geyser_id, "minecraft:slime"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            mob: MobEntity::with_position(geyser_id, "minecraft:slime", position),
        }
    }

    /// Set slime scale from Java metadata
    ///
    /// Based on Java's setSlimeScale(IntEntityMetadata).
    /// Scale is 0.10 + size value.
    pub fn set_slime_scale(&self, size: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;
        let scale = 0.10 + size as f32;
        self.mob
            .base()
            .set_entity_data(ENTITY_DATA_SCALE, EntityDataValue::Float(scale));
    }

    /// Check if this is an enemy (always true for slime)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.mob.base().build_entity_data()
    }
}

impl Leashable for SlimeEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }
}

impl Entity for SlimeEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:slime"
    }
}

/// Magma cube entity
///
/// Magma cubes are Nether variants of slimes that bounce and split.
/// They have a special jump animation that needs to be sent to Bedrock.
pub struct MagmaCubeEntity {
    /// The mob entity this magma cube wraps
    mob: MobEntity,

    /// Track on_ground state for jump detection
    was_on_ground: std::sync::atomic::AtomicBool,
}

impl MagmaCubeEntity {
    /// Create a new magma cube entity
    pub fn new(geyser_id: u64) -> Self {
        use std::sync::atomic::AtomicBool;
        Self {
            mob: MobEntity::new(geyser_id, "minecraft:magma_cube"),
            was_on_ground: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        use std::sync::atomic::AtomicBool;
        Self {
            mob: MobEntity::with_position(geyser_id, "minecraft:magma_cube", position),
            was_on_ground: AtomicBool::new(false),
        }
    }

    /// Set magma cube scale (same as slime)
    pub fn set_slime_scale(&self, size: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;
        let scale = 0.10 + size as f32;
        self.mob
            .base()
            .set_entity_data(ENTITY_DATA_SCALE, EntityDataValue::Float(scale));
    }

    /// Update jump animation when ground state changes
    ///
    /// Based on Java's updateJump(boolean).
    /// Sends CLIENT_EVENT to trigger jump animation on Bedrock.
    pub fn update_jump(&self, new_on_ground: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;
        use std::sync::atomic::Ordering;

        let was_on_ground = self.was_on_ground.load(Ordering::Relaxed);
        if new_on_ground != was_on_ground {
            // 1 = landed, 2 = jumped
            let event: i8 = if new_on_ground { 1 } else { 2 };
            self.mob
                .base()
                .set_entity_data(ENTITY_DATA_CLIENT_EVENT, EntityDataValue::Byte(event));
            self.was_on_ground.store(new_on_ground, Ordering::Relaxed);
        }
    }

    /// Check if this is an enemy (always true for magma cube)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.mob.base().build_entity_data()
    }
}

impl Leashable for MagmaCubeEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }
}

impl Entity for MagmaCubeEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:magma_cube"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slime_creation() {
        let slime = SlimeEntity::new(123);
        assert_eq!(slime.geyser_id(), 123);
        assert_eq!(slime.bedrock_entity_type(), "minecraft:slime");
        assert!(slime.is_enemy());
    }

    #[test]
    fn test_slime_scale() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let slime = SlimeEntity::new(1);
        slime.set_slime_scale(2);

        let data = slime.build_entity_data();
        if let Some(EntityDataValue::Float(scale)) = data.entries.get(&ENTITY_DATA_SCALE) {
            // 0.10 + 2 = 2.10
            assert!((*scale - 2.10).abs() < 0.001, "Expected scale ~2.10, got {}", scale);
        } else {
            panic!("Expected scale to be set");
        }
    }

    #[test]
    fn test_magma_cube_creation() {
        let cube = MagmaCubeEntity::new(456);
        assert_eq!(cube.geyser_id(), 456);
        assert_eq!(cube.bedrock_entity_type(), "minecraft:magma_cube");
        assert!(cube.is_enemy());
    }

    #[test]
    fn test_magma_cube_jump() {
        use bedrock_protocol_rs::types::EntityDataValue;
        use std::sync::atomic::Ordering;

        let cube = MagmaCubeEntity::new(1);

        // Jump (was on ground, now in air)
        cube.was_on_ground.store(true, Ordering::Relaxed);
        cube.update_jump(false);
        let data = cube.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_CLIENT_EVENT),
            Some(EntityDataValue::Byte(2)) // 2 = jumped
        ));

        // Land (was in air, now on ground)
        cube.update_jump(true);
        let data = cube.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_CLIENT_EVENT),
            Some(EntityDataValue::Byte(1)) // 1 = landed
        ));
    }
}
