//! Breeze entity - wind-based hostile mob
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/BreezeEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/BreezeEntity.java
//!
//! Breezes are wind-themed mobs found in trial chambers.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Pose types for breeze entity
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pose {
    Standing,
    FallFlying,
    Sleeping,
    Swimming,
    SpinAttack,
    Sneaking,
    LongJumping,
    Dying,
    Croaking,
    UsingTongue,
    Sitting,
    Roaring,
    Sniffing,
    Emerging,
    Digging,
    Sliding,
    Shooting,
    Inhaling,
}

/// Breeze entity
///
/// Breezes are wind-based hostile mobs that shoot wind charge projectiles.
pub struct BreezeEntity {
    /// The monster entity this breeze wraps
    monster: MonsterEntity,
}

impl BreezeEntity {
    /// Create a new breeze entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:breeze"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:breeze", position),
        }
    }

    /// Set pose from Java metadata
    ///
    /// Based on Java's setPose(Pose).
    pub fn set_pose(&self, pose: Pose) {
        self.monster.base().set_flag(
            EntityFlag::FacingTargetToRangeAttack,
            pose == Pose::Shooting,
        );
        self.monster.base().set_flag(
            EntityFlag::JumpGoalJump,
            pose == Pose::Inhaling,
        );
    }

    /// Check if this is an enemy (always true for breeze)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for BreezeEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for BreezeEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:breeze"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_breeze_creation() {
        let breeze = BreezeEntity::new(123);
        assert_eq!(breeze.geyser_id(), 123);
        assert_eq!(breeze.bedrock_entity_type(), "minecraft:breeze");
        assert!(breeze.is_enemy());
    }

    #[test]
    fn test_breeze_pose_shooting() {
        let breeze = BreezeEntity::new(1);
        breeze.set_pose(Pose::Shooting);
        assert!(breeze.monster.base().get_flag(EntityFlag::FacingTargetToRangeAttack));
        assert!(!breeze.monster.base().get_flag(EntityFlag::JumpGoalJump));
    }

    #[test]
    fn test_breeze_pose_inhaling() {
        let breeze = BreezeEntity::new(1);
        breeze.set_pose(Pose::Inhaling);
        assert!(!breeze.monster.base().get_flag(EntityFlag::FacingTargetToRangeAttack));
        assert!(breeze.monster.base().get_flag(EntityFlag::JumpGoalJump));
    }

    #[test]
    fn test_breeze_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let breeze = BreezeEntity::with_position(333, pos);
        assert_eq!(breeze.position().x, 100.0);
        assert_eq!(breeze.position().y, 64.0);
        assert_eq!(breeze.position().z, -50.0);
    }
}
