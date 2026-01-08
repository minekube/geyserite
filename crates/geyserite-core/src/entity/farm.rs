//! Farm animal entities - chickens, cows, pigs, mooshrooms
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/farm/ChickenEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/farm/CowEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/farm/PigEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/MooshroomEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2; // EntityDataTypes.VARIANT

/// Temperature variants for farm animals
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemperatureVariant {
    Temperate = 0,
    Warm = 1,
    Cold = 2,
}

impl TemperatureVariant {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Temperate,
            1 => Self::Warm,
            2 => Self::Cold,
            _ => Self::Temperate,
        }
    }
}

/// Chicken entity
///
/// Chickens are farm animals that lay eggs and can be bred with seeds.
pub struct ChickenEntity {
    /// The animal entity this chicken wraps
    animal: AnimalEntity,
    /// Climate variant (temperate/warm/cold)
    climate_variant: parking_lot::RwLock<TemperatureVariant>,
}

impl ChickenEntity {
    /// Create a new chicken entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:chicken", AnimalFoodType::Seeds),
            climate_variant: parking_lot::RwLock::new(TemperatureVariant::Temperate),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:chicken",
                position,
                AnimalFoodType::Seeds,
            ),
            climate_variant: parking_lot::RwLock::new(TemperatureVariant::Temperate),
        }
    }

    /// Set climate variant
    pub fn set_climate_variant(&self, variant: TemperatureVariant) {
        *self.climate_variant.write() = variant;
    }

    /// Get climate variant
    pub fn climate_variant(&self) -> TemperatureVariant {
        *self.climate_variant.read()
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for ChickenEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for ChickenEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:chicken"
    }
}

/// Cow entity
///
/// Cows are farm animals that can be milked with a bucket.
pub struct CowEntity {
    /// The animal entity this cow wraps
    animal: AnimalEntity,
    /// Climate variant (temperate/warm/cold)
    climate_variant: parking_lot::RwLock<TemperatureVariant>,
}

impl CowEntity {
    /// Create a new cow entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:cow", AnimalFoodType::Wheat),
            climate_variant: parking_lot::RwLock::new(TemperatureVariant::Temperate),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:cow",
                position,
                AnimalFoodType::Wheat,
            ),
            climate_variant: parking_lot::RwLock::new(TemperatureVariant::Temperate),
        }
    }

    /// Set climate variant
    pub fn set_climate_variant(&self, variant: TemperatureVariant) {
        *self.climate_variant.write() = variant;
    }

    /// Get climate variant
    pub fn climate_variant(&self) -> TemperatureVariant {
        *self.climate_variant.read()
    }

    /// Check if this cow can be milked (not a baby)
    pub fn can_be_milked(&self) -> bool {
        !self.animal.mob().base().get_flag(EntityFlag::Baby)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for CowEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for CowEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:cow"
    }
}

/// Pig entity
///
/// Pigs are farm animals that can be saddled and ridden.
pub struct PigEntity {
    /// The animal entity this pig wraps
    animal: AnimalEntity,
    /// Climate variant (temperate/warm/cold)
    climate_variant: parking_lot::RwLock<TemperatureVariant>,
    /// Boost time remaining (for carrot on a stick)
    boost_time: AtomicI32,
}

impl PigEntity {
    /// Create a new pig entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:pig", AnimalFoodType::PigFood),
            climate_variant: parking_lot::RwLock::new(TemperatureVariant::Temperate),
            boost_time: AtomicI32::new(0),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:pig",
                position,
                AnimalFoodType::PigFood,
            ),
            climate_variant: parking_lot::RwLock::new(TemperatureVariant::Temperate),
            boost_time: AtomicI32::new(0),
        }
    }

    /// Set climate variant
    pub fn set_climate_variant(&self, variant: TemperatureVariant) {
        *self.climate_variant.write() = variant;
    }

    /// Get climate variant
    pub fn climate_variant(&self) -> TemperatureVariant {
        *self.climate_variant.read()
    }

    /// Set saddled state
    pub fn set_saddled(&self, saddled: bool) {
        self.animal.mob().base().set_flag(EntityFlag::Saddled, saddled);
    }

    /// Check if saddled
    pub fn is_saddled(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Saddled)
    }

    /// Set boost time from Java metadata
    ///
    /// Based on Java's setBoost(IntEntityMetadata).
    pub fn set_boost(&self, boost_time: i32) {
        self.boost_time.store(boost_time, Ordering::Relaxed);
    }

    /// Get remaining boost time
    pub fn boost_time(&self) -> i32 {
        self.boost_time.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for PigEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for PigEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:pig"
    }
}

/// Mooshroom variant
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MooshroomVariant {
    Red = 0,
    Brown = 1,
}

impl MooshroomVariant {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Red,
            1 => Self::Brown,
            _ => Self::Red,
        }
    }
}

/// Mooshroom entity
///
/// Mooshrooms are mushroom-covered cows that can be sheared.
pub struct MooshroomEntity {
    /// The cow entity this mooshroom wraps
    cow: CowEntity,
    /// Whether this is a brown mooshroom
    is_brown: AtomicBool,
}

impl MooshroomEntity {
    /// Create a new mooshroom entity
    pub fn new(geyser_id: u64) -> Self {
        // Mooshrooms use wheat food like regular cows
        let cow = CowEntity::new(geyser_id);
        // Override entity type - done through bedrock_entity_type()
        Self {
            cow,
            is_brown: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            cow: CowEntity::with_position(geyser_id, position),
            is_brown: AtomicBool::new(false),
        }
    }

    /// Set mooshroom variant
    ///
    /// Based on Java's setMooshroomVariant(IntEntityMetadata).
    pub fn set_mooshroom_variant(&self, variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.is_brown.store(variant == 1, Ordering::Relaxed);
        self.cow.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant),
        );
    }

    /// Check if this is a brown mooshroom
    pub fn is_brown(&self) -> bool {
        self.is_brown.load(Ordering::Relaxed)
    }

    /// Check if this mooshroom can be sheared (not a baby and alive)
    pub fn can_be_sheared(&self) -> bool {
        !self.cow.animal.mob().base().get_flag(EntityFlag::Baby)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.cow.animal.mob().base().build_entity_data()
    }
}

impl Leashable for MooshroomEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.cow.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.cow.leash_holder_bedrock_id()
    }
}

impl Entity for MooshroomEntity {
    fn base(&self) -> &EntityBase {
        self.cow.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:mooshroom"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_chicken_creation() {
        let chicken = ChickenEntity::new(123);
        assert_eq!(chicken.geyser_id(), 123);
        assert_eq!(chicken.bedrock_entity_type(), "minecraft:chicken");
    }

    #[test]
    fn test_chicken_climate_variant() {
        let chicken = ChickenEntity::new(1);
        chicken.set_climate_variant(TemperatureVariant::Cold);
        assert_eq!(chicken.climate_variant(), TemperatureVariant::Cold);
    }

    #[test]
    fn test_cow_creation() {
        let cow = CowEntity::new(123);
        assert_eq!(cow.geyser_id(), 123);
        assert_eq!(cow.bedrock_entity_type(), "minecraft:cow");
    }

    #[test]
    fn test_cow_milking() {
        let cow = CowEntity::new(1);

        // Adult cow can be milked
        assert!(cow.can_be_milked());

        // Baby cow cannot be milked
        cow.animal.mob().base().set_flag(EntityFlag::Baby, true);
        assert!(!cow.can_be_milked());
    }

    #[test]
    fn test_pig_creation() {
        let pig = PigEntity::new(123);
        assert_eq!(pig.geyser_id(), 123);
        assert_eq!(pig.bedrock_entity_type(), "minecraft:pig");
    }

    #[test]
    fn test_pig_saddled() {
        let pig = PigEntity::new(1);

        assert!(!pig.is_saddled());
        pig.set_saddled(true);
        assert!(pig.is_saddled());
    }

    #[test]
    fn test_pig_boost() {
        let pig = PigEntity::new(1);
        pig.set_boost(100);
        assert_eq!(pig.boost_time(), 100);
    }

    #[test]
    fn test_mooshroom_creation() {
        let mooshroom = MooshroomEntity::new(123);
        assert_eq!(mooshroom.geyser_id(), 123);
        assert_eq!(mooshroom.bedrock_entity_type(), "minecraft:mooshroom");
    }

    #[test]
    fn test_mooshroom_variant() {
        let mooshroom = MooshroomEntity::new(1);

        // Default is red
        assert!(!mooshroom.is_brown());

        // Set to brown
        mooshroom.set_mooshroom_variant(1);
        assert!(mooshroom.is_brown());

        let data = mooshroom.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(1))
        ));
    }

    #[test]
    fn test_mooshroom_shearing() {
        let mooshroom = MooshroomEntity::new(1);

        // Adult mooshroom can be sheared
        assert!(mooshroom.can_be_sheared());

        // Baby mooshroom cannot be sheared
        mooshroom.cow.animal.mob().base().set_flag(EntityFlag::Baby, true);
        assert!(!mooshroom.can_be_sheared());
    }
}
