//! Horse-type entities
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/horse/HorseEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/LlamaEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/CamelEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/ChestedHorseEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/AbstractHorseEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/horse

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2;
/// Entity data type ID for mark variant
const ENTITY_DATA_MARK_VARIANT: u32 = 26;
/// Entity data type ID for strength
const ENTITY_DATA_STRENGTH: u32 = 27;
/// Entity data type ID for container type
const ENTITY_DATA_CONTAINER_TYPE: u32 = 53;
/// Entity data type ID for container strength modifier
const ENTITY_DATA_CONTAINER_STRENGTH_MODIFIER: u32 = 54;
/// Entity data type ID for horse flags
const ENTITY_DATA_HORSE_FLAGS: u32 = 61;

/// Horse container type (for inventory)
const HORSE_CONTAINER_TYPE: u8 = 12;

/// Horse entity
///
/// Basic horse with color and marking variants.
pub struct HorseEntity {
    /// The animal entity this horse wraps
    animal: AnimalEntity,
    /// Horse variant (color)
    variant: AtomicI32,
    /// Mark variant (pattern)
    mark_variant: AtomicI32,
}

impl HorseEntity {
    /// Create a new horse entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:horse", AnimalFoodType::HorseFood),
            variant: AtomicI32::new(0),
            mark_variant: AtomicI32::new(0),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:horse",
                position,
                AnimalFoodType::HorseFood,
            ),
            variant: AtomicI32::new(0),
            mark_variant: AtomicI32::new(0),
        }
    }

    /// Set horse variant from Java metadata
    ///
    /// Value encodes color in lower byte and marking in bits 8-11.
    pub fn set_horse_variant(&self, value: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let color = value & 255;
        let marking = (value >> 8) % 5;
        
        self.variant.store(color, Ordering::Relaxed);
        self.mark_variant.store(marking, Ordering::Relaxed);
        
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(color),
        );
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_MARK_VARIANT,
            EntityDataValue::Int(marking),
        );
    }

    /// Get color variant
    pub fn variant(&self) -> i32 {
        self.variant.load(Ordering::Relaxed)
    }

    /// Get mark variant
    pub fn mark_variant(&self) -> i32 {
        self.mark_variant.load(Ordering::Relaxed)
    }
}

impl Leashable for HorseEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for HorseEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:horse"
    }
}

/// Llama entity
///
/// Llamas can carry cargo and have strength attribute.
pub struct LlamaEntity {
    /// The animal entity this llama wraps
    animal: AnimalEntity,
    /// Llama strength (affects inventory size)
    strength: AtomicI32,
    /// Has chest
    has_chest: AtomicBool,
    /// Variant
    variant: AtomicI32,
}

impl LlamaEntity {
    /// Container strength modifier (3 slots per strength)
    pub const CONTAINER_STRENGTH_MODIFIER: i32 = 3;

    /// Create a new llama entity
    pub fn new(geyser_id: u64) -> Self {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let entity = Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:llama", AnimalFoodType::HayBale),
            strength: AtomicI32::new(1),
            has_chest: AtomicBool::new(false),
            variant: AtomicI32::new(0),
        };
        
        entity.animal.mob().base().set_entity_data(
            ENTITY_DATA_CONTAINER_STRENGTH_MODIFIER,
            EntityDataValue::Int(Self::CONTAINER_STRENGTH_MODIFIER),
        );
        
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let entity = Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:llama",
                position,
                AnimalFoodType::HayBale,
            ),
            strength: AtomicI32::new(1),
            has_chest: AtomicBool::new(false),
            variant: AtomicI32::new(0),
        };
        
        entity.animal.mob().base().set_entity_data(
            ENTITY_DATA_CONTAINER_STRENGTH_MODIFIER,
            EntityDataValue::Int(Self::CONTAINER_STRENGTH_MODIFIER),
        );
        
        entity
    }

    /// Set llama strength (clamped to 1-5)
    pub fn set_strength(&self, strength: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let clamped = strength.clamp(1, 5);
        self.strength.store(clamped, Ordering::Relaxed);
        
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_STRENGTH,
            EntityDataValue::Int(clamped),
        );
    }

    /// Get strength
    pub fn strength(&self) -> i32 {
        self.strength.load(Ordering::Relaxed)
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

    /// Set has chest
    pub fn set_has_chest(&self, has_chest: bool) {
        self.has_chest.store(has_chest, Ordering::Relaxed);
        self.animal.mob().base().set_flag(EntityFlag::Chested, has_chest);
    }

    /// Check if has chest
    pub fn has_chest(&self) -> bool {
        self.has_chest.load(Ordering::Relaxed)
    }
}

impl Leashable for LlamaEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for LlamaEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:llama"
    }
}

/// Camel entity
///
/// Camels are rideable desert animals that can dash.
pub struct CamelEntity {
    /// The animal entity this camel wraps
    animal: AnimalEntity,
    /// Is dashing
    is_dashing: AtomicBool,
    /// Is sitting
    is_sitting: AtomicBool,
    /// Last pose tick
    last_pose_tick: AtomicI64,
}

impl CamelEntity {
    /// Height difference when sitting
    pub const SITTING_HEIGHT_DIFFERENCE: f32 = 1.43;

    /// Create a new camel entity
    pub fn new(geyser_id: u64) -> Self {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let entity = Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:camel", AnimalFoodType::None),
            is_dashing: AtomicBool::new(false),
            is_sitting: AtomicBool::new(false),
            last_pose_tick: AtomicI64::new(0),
        };
        
        entity.animal.mob().base().set_entity_data(
            ENTITY_DATA_CONTAINER_TYPE,
            EntityDataValue::Byte(HORSE_CONTAINER_TYPE as i8),
        );
        entity.animal.mob().base().set_flag(EntityFlag::Tamed, true);
        
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let entity = Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:camel",
                position,
                AnimalFoodType::None,
            ),
            is_dashing: AtomicBool::new(false),
            is_sitting: AtomicBool::new(false),
            last_pose_tick: AtomicI64::new(0),
        };
        
        entity.animal.mob().base().set_entity_data(
            ENTITY_DATA_CONTAINER_TYPE,
            EntityDataValue::Byte(HORSE_CONTAINER_TYPE as i8),
        );
        entity.animal.mob().base().set_flag(EntityFlag::Tamed, true);
        
        entity
    }

    /// Set horse flags from Java metadata
    pub fn set_horse_flags(&self, flags: u8) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        // Eating flag
        let eating = (flags & 0x10) == 0x10;
        self.animal.mob().base().set_flag(EntityFlag::Eating, eating);
        
        // Standing flag
        let standing = (flags & 0x20) == 0x20;
        self.animal.mob().base().set_flag(EntityFlag::Standing, standing);
        
        // Calculate horse flags
        let mut horse_flags = 0;
        // Open mouth -> horse flag 0x80
        if (flags & 0x40) == 0x40 {
            horse_flags |= 0x80;
        }
        // Eating when no mouth open -> horse flag 0x20
        if eating && (flags & 0x40) != 0x40 {
            horse_flags |= 0x20;
        }
        
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_HORSE_FLAGS,
            EntityDataValue::Int(horse_flags),
        );
    }

    /// Set dashing state
    pub fn set_dashing(&self, dashing: bool) {
        self.is_dashing.store(dashing, Ordering::Relaxed);
        if dashing {
            self.animal.mob().base().set_flag(EntityFlag::HasDashCooldown, true);
        }
    }

    /// Set sitting state
    pub fn set_sitting(&self, sitting: bool) {
        self.is_sitting.store(sitting, Ordering::Relaxed);
        self.animal.mob().base().set_flag(EntityFlag::Sitting, sitting);
    }

    /// Set last pose tick
    pub fn set_last_pose_tick(&self, tick: i64) {
        self.last_pose_tick.store(tick, Ordering::Relaxed);
    }

    /// Get last pose tick
    pub fn last_pose_tick(&self) -> i64 {
        self.last_pose_tick.load(Ordering::Relaxed)
    }

    /// Check if sitting
    pub fn is_sitting(&self) -> bool {
        self.is_sitting.load(Ordering::Relaxed)
    }

    /// Check if dashing
    pub fn is_dashing(&self) -> bool {
        self.is_dashing.load(Ordering::Relaxed)
    }

    /// Camels cannot climb
    pub fn can_climb(&self) -> bool {
        false
    }
}

impl Leashable for CamelEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for CamelEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:camel"
    }
}

/// Donkey entity
pub struct DonkeyEntity {
    /// The animal entity this donkey wraps
    animal: AnimalEntity,
    /// Has chest
    has_chest: AtomicBool,
}

impl DonkeyEntity {
    /// Create a new donkey entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:donkey", AnimalFoodType::HorseFood),
            has_chest: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:donkey",
                position,
                AnimalFoodType::HorseFood,
            ),
            has_chest: AtomicBool::new(false),
        }
    }

    /// Set has chest
    pub fn set_has_chest(&self, has_chest: bool) {
        self.has_chest.store(has_chest, Ordering::Relaxed);
        self.animal.mob().base().set_flag(EntityFlag::Chested, has_chest);
    }
}

impl Leashable for DonkeyEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for DonkeyEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:donkey"
    }
}

/// Mule entity
pub struct MuleEntity {
    /// The animal entity this mule wraps
    animal: AnimalEntity,
    /// Has chest
    has_chest: AtomicBool,
}

impl MuleEntity {
    /// Create a new mule entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:mule", AnimalFoodType::HorseFood),
            has_chest: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:mule",
                position,
                AnimalFoodType::HorseFood,
            ),
            has_chest: AtomicBool::new(false),
        }
    }

    /// Set has chest
    pub fn set_has_chest(&self, has_chest: bool) {
        self.has_chest.store(has_chest, Ordering::Relaxed);
        self.animal.mob().base().set_flag(EntityFlag::Chested, has_chest);
    }
}

impl Leashable for MuleEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for MuleEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:mule"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_horse_variant() {
        let horse = HorseEntity::new(1);
        horse.set_horse_variant(0x0301); // marking 3, color 1
        assert_eq!(horse.variant(), 1);
        assert_eq!(horse.mark_variant(), 3);
    }

    #[test]
    fn test_llama_strength() {
        let llama = LlamaEntity::new(1);
        llama.set_strength(10); // Should clamp to 5
        assert_eq!(llama.strength(), 5);
        llama.set_strength(0); // Should clamp to 1
        assert_eq!(llama.strength(), 1);
    }

    #[test]
    fn test_camel_constants() {
        assert!((CamelEntity::SITTING_HEIGHT_DIFFERENCE - 1.43).abs() < f32::EPSILON);
    }

    #[test]
    fn test_camel_sitting() {
        let camel = CamelEntity::new(1);
        assert!(!camel.is_sitting());
        camel.set_sitting(true);
        assert!(camel.is_sitting());
    }
}
