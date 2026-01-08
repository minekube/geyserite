//! Skeleton entities - undead ranged mobs
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/AbstractSkeletonEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/AbstractSkeletonEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/SkeletonEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/SkeletonEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/BoggedEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/BoggedEntity.java
//!
//! Skeletons are undead hostile mobs that attack with bows.

use std::sync::atomic::{AtomicBool, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for target entity ID
const ENTITY_DATA_TARGET_EID: u32 = 5; // EntityDataTypes.TARGET_EID

/// Abstract skeleton entity base class
///
/// Skeletons raise their arms when attacking and use bows.
pub struct AbstractSkeletonEntity {
    /// The monster entity this skeleton wraps
    monster: MonsterEntity,
    /// Whether the skeleton is currently aggressive (holding bow)
    is_aggressive: AtomicBool,
}

impl AbstractSkeletonEntity {
    /// Create a new abstract skeleton entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, entity_type),
            is_aggressive: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, entity_type, position),
            is_aggressive: AtomicBool::new(false),
        }
    }

    /// Set mob flags from Java metadata
    ///
    /// Based on Java's setMobFlags(ByteEntityMetadata).
    /// Bit 2: Is aggressive (raising arms for attack)
    pub fn set_mob_flags(&self, flags: u8, is_holding_bow: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let aggressive = (flags & 0x04) == 0x04;
        self.is_aggressive.store(aggressive, Ordering::Relaxed);

        // A bit of a loophole so the hands get raised - set the target ID to its own ID
        let target_eid = if aggressive { self.geyser_id() as i64 } else { 0 };
        self.monster
            .base()
            .set_entity_data(ENTITY_DATA_TARGET_EID, EntityDataValue::Long(target_eid));

        // Only show bow attack animation if actually holding a bow
        let facing_target = aggressive && is_holding_bow;
        self.monster
            .base()
            .set_flag(EntityFlag::FacingTargetToRangeAttack, facing_target);
    }

    /// Check if the skeleton is currently aggressive
    pub fn is_aggressive(&self) -> bool {
        self.is_aggressive.load(Ordering::Relaxed)
    }

    /// Whether this entity uses arm swing attack animation
    pub fn use_arm_swing_attack(&self) -> bool {
        true
    }

    /// Check if this is an enemy (always true for skeleton)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for AbstractSkeletonEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for AbstractSkeletonEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.monster.bedrock_entity_type()
    }
}

/// Skeleton entity
///
/// Regular skeletons can convert to strays when frozen.
pub struct SkeletonEntity {
    /// Base skeleton entity
    skeleton: AbstractSkeletonEntity,
    /// Whether the skeleton is converting to a stray
    converting_to_stray: AtomicBool,
}

impl SkeletonEntity {
    /// Create a new skeleton entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            skeleton: AbstractSkeletonEntity::new(geyser_id, "minecraft:skeleton"),
            converting_to_stray: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            skeleton: AbstractSkeletonEntity::with_position(geyser_id, "minecraft:skeleton", position),
            converting_to_stray: AtomicBool::new(false),
        }
    }

    /// Set whether the skeleton is converting to a stray
    ///
    /// Based on Java's setConvertingToStray(BooleanEntityMetadata).
    pub fn set_converting_to_stray(&self, converting: bool) {
        self.converting_to_stray.store(converting, Ordering::Relaxed);
        self.skeleton.monster.base().set_flag(EntityFlag::Shaking, converting);
    }

    /// Check if the skeleton is converting to a stray
    pub fn is_converting_to_stray(&self) -> bool {
        self.converting_to_stray.load(Ordering::Relaxed)
    }

    /// Check if the skeleton is shaking (converting)
    pub fn is_shaking(&self) -> bool {
        self.is_converting_to_stray()
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.skeleton.build_entity_data()
    }
}

impl Leashable for SkeletonEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.skeleton.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.skeleton.leash_holder_bedrock_id()
    }
}

impl Entity for SkeletonEntity {
    fn base(&self) -> &EntityBase {
        self.skeleton.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:skeleton"
    }
}

/// Bogged entity
///
/// Bogged are mushroom-covered skeletons that can be sheared.
pub struct BoggedEntity {
    /// Base skeleton entity
    skeleton: AbstractSkeletonEntity,
    /// Whether the bogged has been sheared
    sheared: AtomicBool,
}

impl BoggedEntity {
    /// Create a new bogged entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            skeleton: AbstractSkeletonEntity::new(geyser_id, "minecraft:bogged"),
            sheared: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            skeleton: AbstractSkeletonEntity::with_position(geyser_id, "minecraft:bogged", position),
            sheared: AtomicBool::new(false),
        }
    }

    /// Set whether the bogged has been sheared
    ///
    /// Based on Java's setSheared(BooleanEntityMetadata).
    pub fn set_sheared(&self, sheared: bool) {
        self.sheared.store(sheared, Ordering::Relaxed);
        self.skeleton.monster.base().set_flag(EntityFlag::Sheared, sheared);
    }

    /// Check if the bogged has been sheared
    pub fn is_sheared(&self) -> bool {
        self.sheared.load(Ordering::Relaxed)
    }

    /// Check if the bogged is ready for shearing
    pub fn ready_for_shearing(&self) -> bool {
        !self.is_sheared() && self.skeleton.monster.base().is_valid()
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.skeleton.build_entity_data()
    }
}

impl Leashable for BoggedEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.skeleton.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.skeleton.leash_holder_bedrock_id()
    }
}

impl Entity for BoggedEntity {
    fn base(&self) -> &EntityBase {
        self.skeleton.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:bogged"
    }
}

/// Wither skeleton entity
///
/// Wither skeletons are large black skeletons found in Nether fortresses.
pub struct WitherSkeletonEntity {
    /// Base skeleton entity
    skeleton: AbstractSkeletonEntity,
}

impl WitherSkeletonEntity {
    /// Create a new wither skeleton entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            skeleton: AbstractSkeletonEntity::new(geyser_id, "minecraft:wither_skeleton"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            skeleton: AbstractSkeletonEntity::with_position(
                geyser_id,
                "minecraft:wither_skeleton",
                position,
            ),
        }
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.skeleton.build_entity_data()
    }
}

impl Leashable for WitherSkeletonEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.skeleton.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.skeleton.leash_holder_bedrock_id()
    }
}

impl Entity for WitherSkeletonEntity {
    fn base(&self) -> &EntityBase {
        self.skeleton.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:wither_skeleton"
    }
}

/// Stray entity
///
/// Strays are frozen variants of skeletons that shoot slowness arrows.
pub struct StrayEntity {
    /// Base skeleton entity
    skeleton: AbstractSkeletonEntity,
}

impl StrayEntity {
    /// Create a new stray entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            skeleton: AbstractSkeletonEntity::new(geyser_id, "minecraft:stray"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            skeleton: AbstractSkeletonEntity::with_position(geyser_id, "minecraft:stray", position),
        }
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.skeleton.build_entity_data()
    }
}

impl Leashable for StrayEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.skeleton.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.skeleton.leash_holder_bedrock_id()
    }
}

impl Entity for StrayEntity {
    fn base(&self) -> &EntityBase {
        self.skeleton.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:stray"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_abstract_skeleton_creation() {
        let skeleton = AbstractSkeletonEntity::new(123, "minecraft:skeleton");
        assert_eq!(skeleton.geyser_id(), 123);
        assert!(skeleton.is_enemy());
        assert!(skeleton.use_arm_swing_attack());
    }

    #[test]
    fn test_skeleton_creation() {
        let skeleton = SkeletonEntity::new(456);
        assert_eq!(skeleton.geyser_id(), 456);
        assert_eq!(skeleton.bedrock_entity_type(), "minecraft:skeleton");
        assert!(!skeleton.is_converting_to_stray());
    }

    #[test]
    fn test_skeleton_converting() {
        let skeleton = SkeletonEntity::new(1);

        skeleton.set_converting_to_stray(true);
        assert!(skeleton.is_converting_to_stray());
        assert!(skeleton.is_shaking());

        skeleton.set_converting_to_stray(false);
        assert!(!skeleton.is_converting_to_stray());
    }

    #[test]
    fn test_bogged_creation() {
        let bogged = BoggedEntity::new(789);
        assert_eq!(bogged.geyser_id(), 789);
        assert_eq!(bogged.bedrock_entity_type(), "minecraft:bogged");
        assert!(!bogged.is_sheared());
    }

    #[test]
    fn test_bogged_shearing() {
        let bogged = BoggedEntity::new(1);

        // Set as valid so it can be sheared
        bogged.skeleton.monster.base().set_valid(true);

        // Initially can be sheared
        assert!(bogged.ready_for_shearing());

        bogged.set_sheared(true);
        assert!(bogged.is_sheared());
        assert!(!bogged.ready_for_shearing());

        bogged.set_sheared(false);
        assert!(!bogged.is_sheared());
        assert!(bogged.ready_for_shearing());
    }

    #[test]
    fn test_wither_skeleton_creation() {
        let wither = WitherSkeletonEntity::new(111);
        assert_eq!(wither.geyser_id(), 111);
        assert_eq!(wither.bedrock_entity_type(), "minecraft:wither_skeleton");
    }

    #[test]
    fn test_stray_creation() {
        let stray = StrayEntity::new(222);
        assert_eq!(stray.geyser_id(), 222);
        assert_eq!(stray.bedrock_entity_type(), "minecraft:stray");
    }

    #[test]
    fn test_skeleton_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let skeleton = SkeletonEntity::with_position(333, pos);
        assert_eq!(skeleton.position().x, 100.0);
        assert_eq!(skeleton.position().y, 64.0);
        assert_eq!(skeleton.position().z, -50.0);
    }
}
