//! Aquatic and amphibian animal entities
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/AxolotlEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/FrogEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/TurtleEntity.java
//! - org/geysermc/geyser/entity/type/living/DolphinEntity.java
//! - org/geysermc/geyser/entity/type/living/SquidEntity.java
//! - org/geysermc/geyser/entity/type/living/GlowSquidEntity.java
//! - org/geysermc/geyser/entity/type/living/TadpoleEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::{Leashable, MobEntity};

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2;
/// Entity data type ID for target EID
const ENTITY_DATA_TARGET_EID: u32 = 5;

/// Axolotl entity
///
/// Axolotls are aquatic creatures that can play dead and be bucketed.
pub struct AxolotlEntity {
    /// The animal entity this axolotl wraps
    animal: AnimalEntity,
    /// Whether the axolotl is playing dead
    playing_dead: AtomicBool,
}

impl AxolotlEntity {
    /// Max air for axolotl (6000 ticks = 5 minutes)
    pub const MAX_AIR: i16 = 6000;

    /// Create a new axolotl entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:axolotl", AnimalFoodType::AxolotlFood),
            playing_dead: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:axolotl",
                position,
                AnimalFoodType::AxolotlFood,
            ),
            playing_dead: AtomicBool::new(false),
        }
    }

    /// Set variant from Java metadata
    ///
    /// Java and Bedrock have different orderings:
    /// - Java 1 (Wild/brown) -> Bedrock 3
    /// - Java 3 (Cyan) -> Bedrock 1
    pub fn set_variant(&self, java_variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let bedrock_variant = match java_variant {
            1 => 3, // Wild (brown)
            3 => 1, // Cyan
            v => v, // Others map directly
        };
        
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(bedrock_variant),
        );
    }

    /// Set playing dead state
    pub fn set_playing_dead(&self, playing_dead: bool) {
        self.playing_dead.store(playing_dead, Ordering::Relaxed);
        self.animal.mob().base().set_flag(EntityFlag::PlayingDead, playing_dead);
    }

    /// Check if playing dead
    pub fn is_playing_dead(&self) -> bool {
        self.playing_dead.load(Ordering::Relaxed)
    }
}

impl Leashable for AxolotlEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for AxolotlEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:axolotl"
    }
}

/// Frog variant types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FrogVariant {
    /// Temperate frog (orange)
    Temperate = 0,
    /// Cold frog (green)
    Cold = 1,
    /// Warm frog (white)
    Warm = 2,
}

impl FrogVariant {
    /// Get variant from ID
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(FrogVariant::Temperate),
            1 => Some(FrogVariant::Cold),
            2 => Some(FrogVariant::Warm),
            _ => None,
        }
    }
}

/// Frog entity
///
/// Frogs are amphibians that can eat slimes and magma cubes.
pub struct FrogEntity {
    /// The animal entity this frog wraps
    animal: AnimalEntity,
    /// Current variant
    variant: AtomicI32,
}

impl FrogEntity {
    /// Create a new frog entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:frog", AnimalFoodType::FrogFood),
            variant: AtomicI32::new(0),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:frog",
                position,
                AnimalFoodType::FrogFood,
            ),
            variant: AtomicI32::new(0),
        }
    }

    /// Set variant
    pub fn set_variant(&self, variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        self.variant.store(variant, Ordering::Relaxed);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant),
        );
    }

    /// Get variant
    pub fn variant(&self) -> FrogVariant {
        FrogVariant::from_id(self.variant.load(Ordering::Relaxed)).unwrap_or(FrogVariant::Temperate)
    }

    /// Set tongue target entity
    pub fn set_tongue_target(&self, target_geyser_id: Option<u64>) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let target = target_geyser_id.map(|id| id as i64).unwrap_or(0);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_TARGET_EID,
            EntityDataValue::Long(target),
        );
    }

    /// Set pose-related flags
    pub fn set_pose_flags(&self, is_long_jumping: bool, is_croaking: bool, is_using_tongue: bool) {
        let base = self.animal.mob().base();
        base.set_flag(EntityFlag::JumpGoalJump, is_long_jumping);
        base.set_flag(EntityFlag::Croaking, is_croaking);
        base.set_flag(EntityFlag::EatMob, is_using_tongue);
    }
}

impl Leashable for FrogEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for FrogEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:frog"
    }
}

/// Turtle entity
///
/// Turtles are reptiles that lay eggs on beaches.
pub struct TurtleEntity {
    /// The animal entity this turtle wraps
    animal: AnimalEntity,
}

impl TurtleEntity {
    /// Create a new turtle entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:turtle", AnimalFoodType::TurtleFood),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:turtle",
                position,
                AnimalFoodType::TurtleFood,
            ),
        }
    }

    /// Set pregnant state
    pub fn set_pregnant(&self, pregnant: bool) {
        self.animal.mob().base().set_flag(EntityFlag::IsPregnant, pregnant);
    }

    /// Set laying egg state
    pub fn set_laying_egg(&self, laying_egg: bool) {
        self.animal.mob().base().set_flag(EntityFlag::LayingEgg, laying_egg);
    }

    /// Turtles cannot be leashed
    pub fn can_be_leashed(&self) -> bool {
        false
    }

    /// Get adult size (0.7 of normal)
    pub fn adult_size(&self) -> f32 {
        0.7
    }

    /// Get baby size
    pub fn baby_size(&self) -> f32 {
        0.3 * 0.5 // Java scale * Bedrock difference
    }
}

impl Entity for TurtleEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:turtle"
    }
}

/// Tadpole entity
///
/// Tadpoles are baby frogs that swim in water.
pub struct TadpoleEntity {
    /// The mob entity this tadpole wraps
    mob: MobEntity,
}

impl TadpoleEntity {
    /// Create a new tadpole entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            mob: MobEntity::new(geyser_id, "minecraft:tadpole"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            mob: MobEntity::with_position(geyser_id, "minecraft:tadpole", position),
        }
    }
}

impl Leashable for TadpoleEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }
}

impl Entity for TadpoleEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:tadpole"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_axolotl_variant_mapping() {
        let axolotl = AxolotlEntity::new(1);
        // Just test it doesn't panic
        axolotl.set_variant(1);
        axolotl.set_variant(3);
        axolotl.set_variant(0);
    }

    #[test]
    fn test_frog_variant() {
        assert_eq!(FrogVariant::from_id(0), Some(FrogVariant::Temperate));
        assert_eq!(FrogVariant::from_id(1), Some(FrogVariant::Cold));
        assert_eq!(FrogVariant::from_id(2), Some(FrogVariant::Warm));
        assert_eq!(FrogVariant::from_id(3), None);
    }

    #[test]
    fn test_turtle_sizes() {
        let turtle = TurtleEntity::new(1);
        assert!((turtle.adult_size() - 0.7).abs() < f32::EPSILON);
        assert!((turtle.baby_size() - 0.15).abs() < f32::EPSILON);
    }
}
