//! Horse entities - rideable equine animals
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/horse/AbstractHorseEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/HorseEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/ChestedHorseEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/LlamaEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/TraderLlamaEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/CamelEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/ZombieHorseEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/horse/SkeletonHorseEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/horse

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;

/// Entity data type ID for container size
const ENTITY_DATA_CONTAINER_SIZE: u32 = 55; // EntityDataTypes.CONTAINER_SIZE

/// Entity data type ID for container type
const ENTITY_DATA_CONTAINER_TYPE: u32 = 56; // EntityDataTypes.CONTAINER_TYPE

/// Entity data type ID for horse flags
const ENTITY_DATA_HORSE_FLAGS: u32 = 21; // EntityDataTypes.HORSE_FLAGS

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2; // EntityDataTypes.VARIANT

/// Entity data type ID for mark variant
const ENTITY_DATA_MARK_VARIANT: u32 = 26; // EntityDataTypes.MARK_VARIANT

/// Entity data type ID for strength
const ENTITY_DATA_STRENGTH: u32 = 27; // EntityDataTypes.STRENGTH

/// Entity data type ID for container strength modifier
const ENTITY_DATA_CONTAINER_STRENGTH_MODIFIER: u32 = 85; // EntityDataTypes.CONTAINER_STRENGTH_MODIFIER

/// Container type ID for horse
const CONTAINER_TYPE_HORSE: i8 = 12;

/// Abstract horse entity
///
/// Base class for all horse-like entities (horse, donkey, mule, llama, etc.)
pub struct AbstractHorseEntity {
    /// The animal entity this horse wraps
    animal: AnimalEntity,
    /// Container base size
    container_size: i32,
}

impl AbstractHorseEntity {
    /// Create a new abstract horse entity
    pub fn new(geyser_id: u64, entity_type: &'static str, food_type: AnimalFoodType) -> Self {
        let mut entity = Self {
            animal: AnimalEntity::new(geyser_id, entity_type, food_type),
            container_size: 2,
        };
        entity.init_horse();
        entity
    }

    /// Create with position
    pub fn with_position(
        geyser_id: u64,
        entity_type: &'static str,
        position: Vec3f,
        food_type: AnimalFoodType,
    ) -> Self {
        let mut entity = Self {
            animal: AnimalEntity::with_position(geyser_id, entity_type, position, food_type),
            container_size: 2,
        };
        entity.init_horse();
        entity
    }

    /// Create with custom container size
    pub fn with_container_size(
        geyser_id: u64,
        entity_type: &'static str,
        food_type: AnimalFoodType,
        container_size: i32,
    ) -> Self {
        let mut entity = Self {
            animal: AnimalEntity::new(geyser_id, entity_type, food_type),
            container_size,
        };
        entity.init_horse();
        entity
    }

    /// Initialize horse metadata
    fn init_horse(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Specifies the size of the entity's inventory
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_CONTAINER_SIZE,
            EntityDataValue::Int(self.container_size),
        );

        // WASD controlled
        self.animal.mob().base().set_flag(EntityFlag::WasdControlled, true);
    }

    /// Get the animal entity
    pub fn animal(&self) -> &AnimalEntity {
        &self.animal
    }

    /// Set horse flags from Java metadata
    ///
    /// Based on Java's setHorseFlags(ByteEntityMetadata).
    /// Bit 1: unused
    /// Bit 2: tamed
    /// Bit 4: saddled
    /// Bit 5: eating
    /// Bit 6: standing
    /// Bit 7: mouth open
    pub fn set_horse_flags(&self, flags: u8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let tamed = (flags & 0x02) == 0x02;
        self.animal.mob().base().set_flag(EntityFlag::Tamed, tamed);
        self.animal.mob().base().set_flag(EntityFlag::Eating, (flags & 0x10) == 0x10);
        self.animal.mob().base().set_flag(EntityFlag::Standing, (flags & 0x20) == 0x20);

        // Horse flags for Bedrock
        // Bred 0x10
        // Eating 0x20
        // Open mouth 0x80
        let mut horse_flags = 0;
        if (flags & 0x40) == 0x40 {
            horse_flags |= 0x80; // Open mouth
        }

        // Only set eating when we don't have mouth open
        if (flags & 0x10) == 0x10 && (flags & 0x40) != 0x40 {
            horse_flags |= 0x20; // Eating
        }

        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_HORSE_FLAGS,
            EntityDataValue::Int(horse_flags),
        );

        // Set container type if tamed
        let container_type = if tamed { CONTAINER_TYPE_HORSE } else { 0 };
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_CONTAINER_TYPE,
            EntityDataValue::Byte(container_type),
        );
    }

    /// Update saddled state
    pub fn update_saddled(&self, saddled: bool) {
        // Shows the jump meter
        self.animal.mob().base().set_flag(EntityFlag::CanPowerJump, saddled);
        self.animal.mob().base().set_flag(EntityFlag::Saddled, saddled);
    }

    /// Check if saddled
    pub fn is_saddled(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Saddled)
    }

    /// Check if tamed
    pub fn is_tamed(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Tamed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for AbstractHorseEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for AbstractHorseEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.animal.mob().bedrock_entity_type()
    }
}

/// Horse entity
///
/// Regular horses with color/pattern variants.
pub struct HorseEntity {
    /// The abstract horse this horse wraps
    horse: AbstractHorseEntity,
}

impl HorseEntity {
    /// Create a new horse entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            horse: AbstractHorseEntity::new(geyser_id, "minecraft:horse", AnimalFoodType::HorseFood),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            horse: AbstractHorseEntity::with_position(
                geyser_id,
                "minecraft:horse",
                position,
                AnimalFoodType::HorseFood,
            ),
        }
    }

    /// Set horse variant
    ///
    /// Based on Java's setHorseVariant(IntEntityMetadata).
    /// Lower 8 bits: color (0-6)
    /// Bits 8-15: markings (0-4)
    pub fn set_horse_variant(&self, value: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.horse.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(value & 255),
        );
        self.horse.animal.mob().base().set_entity_data(
            ENTITY_DATA_MARK_VARIANT,
            EntityDataValue::Int((value >> 8) % 5),
        );
    }

    /// Set horse flags
    pub fn set_horse_flags(&self, flags: u8) {
        self.horse.set_horse_flags(flags);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.horse.build_entity_data()
    }
}

impl Leashable for HorseEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.horse.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.horse.leash_holder_bedrock_id()
    }
}

impl Entity for HorseEntity {
    fn base(&self) -> &EntityBase {
        self.horse.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:horse"
    }
}

/// Donkey entity
///
/// Donkeys are chested horses that can carry items.
pub struct DonkeyEntity {
    /// The abstract horse this donkey wraps
    horse: AbstractHorseEntity,
}

impl DonkeyEntity {
    /// Create a new donkey entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            horse: AbstractHorseEntity::with_container_size(
                geyser_id,
                "minecraft:donkey",
                AnimalFoodType::HorseFood,
                16,
            ),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut horse = AbstractHorseEntity::with_position(
            geyser_id,
            "minecraft:donkey",
            position,
            AnimalFoodType::HorseFood,
        );
        horse.container_size = 16;
        Self { horse }
    }

    /// Set horse flags
    pub fn set_horse_flags(&self, flags: u8) {
        self.horse.set_horse_flags(flags);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.horse.build_entity_data()
    }
}

impl Leashable for DonkeyEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.horse.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.horse.leash_holder_bedrock_id()
    }
}

impl Entity for DonkeyEntity {
    fn base(&self) -> &EntityBase {
        self.horse.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:donkey"
    }
}

/// Mule entity
///
/// Mules are chested horses (donkey x horse hybrid).
pub struct MuleEntity {
    /// The abstract horse this mule wraps
    horse: AbstractHorseEntity,
}

impl MuleEntity {
    /// Create a new mule entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            horse: AbstractHorseEntity::with_container_size(
                geyser_id,
                "minecraft:mule",
                AnimalFoodType::HorseFood,
                16,
            ),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut horse = AbstractHorseEntity::with_position(
            geyser_id,
            "minecraft:mule",
            position,
            AnimalFoodType::HorseFood,
        );
        horse.container_size = 16;
        Self { horse }
    }

    /// Set horse flags
    pub fn set_horse_flags(&self, flags: u8) {
        self.horse.set_horse_flags(flags);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.horse.build_entity_data()
    }
}

impl Leashable for MuleEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.horse.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.horse.leash_holder_bedrock_id()
    }
}

impl Entity for MuleEntity {
    fn base(&self) -> &EntityBase {
        self.horse.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:mule"
    }
}

/// Llama entity
///
/// Llamas are chested pack animals with variable strength.
pub struct LlamaEntity {
    /// The abstract horse this llama wraps
    horse: AbstractHorseEntity,
    /// Strength (1-5), determines inventory slots
    strength: AtomicI32,
}

impl LlamaEntity {
    /// Create a new llama entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            horse: AbstractHorseEntity::with_container_size(
                geyser_id,
                "minecraft:llama",
                AnimalFoodType::HayBale,
                16,
            ),
            strength: AtomicI32::new(1),
        };
        entity.init_llama();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut horse = AbstractHorseEntity::with_position(
            geyser_id,
            "minecraft:llama",
            position,
            AnimalFoodType::HayBale,
        );
        horse.container_size = 16;
        let mut entity = Self {
            horse,
            strength: AtomicI32::new(1),
        };
        entity.init_llama();
        entity
    }

    /// Initialize llama metadata
    fn init_llama(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // 3 slots for every 1 strength
        self.horse.animal.mob().base().set_entity_data(
            ENTITY_DATA_CONTAINER_STRENGTH_MODIFIER,
            EntityDataValue::Int(3),
        );
    }

    /// Set strength
    ///
    /// Based on Java's setStrength(IntEntityMetadata).
    pub fn set_strength(&self, strength: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let clamped = strength.clamp(1, 5);
        self.strength.store(clamped, Ordering::Relaxed);
        self.horse.animal.mob().base().set_entity_data(
            ENTITY_DATA_STRENGTH,
            EntityDataValue::Int(clamped),
        );
    }

    /// Get strength
    pub fn strength(&self) -> i32 {
        self.strength.load(Ordering::Relaxed)
    }

    /// Set llama variant (color)
    ///
    /// 0 = creamy, 1 = white, 2 = brown, 3 = gray
    pub fn set_variant(&self, variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.horse.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant),
        );
    }

    /// Set horse flags
    pub fn set_horse_flags(&self, flags: u8) {
        self.horse.set_horse_flags(flags);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.horse.build_entity_data()
    }
}

impl Leashable for LlamaEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.horse.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.horse.leash_holder_bedrock_id()
    }
}

impl Entity for LlamaEntity {
    fn base(&self) -> &EntityBase {
        self.horse.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:llama"
    }
}

/// Trader Llama entity
///
/// Llamas owned by wandering traders.
pub struct TraderLlamaEntity {
    /// The llama this trader llama wraps
    llama: LlamaEntity,
}

impl TraderLlamaEntity {
    /// Create a new trader llama entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            llama: LlamaEntity::new(geyser_id),
        };
        entity.init_trader_llama();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            llama: LlamaEntity::with_position(geyser_id, position),
        };
        entity.init_trader_llama();
        entity
    }

    /// Initialize trader llama metadata
    fn init_trader_llama(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Mark variant 1 indicates trader llama
        self.llama.horse.animal.mob().base().set_entity_data(
            ENTITY_DATA_MARK_VARIANT,
            EntityDataValue::Int(1),
        );
    }

    /// Set strength
    pub fn set_strength(&self, strength: i32) {
        self.llama.set_strength(strength);
    }

    /// Set variant
    pub fn set_variant(&self, variant: i32) {
        self.llama.set_variant(variant);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.llama.build_entity_data()
    }
}

impl Leashable for TraderLlamaEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.llama.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.llama.leash_holder_bedrock_id()
    }
}

impl Entity for TraderLlamaEntity {
    fn base(&self) -> &EntityBase {
        self.llama.horse.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:trader_llama"
    }
}

/// Camel entity
///
/// Camels are two-seat rideable animals that can dash.
pub struct CamelEntity {
    /// The abstract horse this camel wraps
    horse: AbstractHorseEntity,
    /// Whether the camel is sitting
    is_sitting: AtomicBool,
    /// Whether the camel has dash cooldown
    has_dash_cooldown: AtomicBool,
    /// Last pose tick for sitting animation
    last_pose_tick: AtomicI64,
}

/// Sitting height difference for camels
pub const CAMEL_SITTING_HEIGHT_DIFFERENCE: f32 = 1.43;

impl CamelEntity {
    /// Create a new camel entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            horse: AbstractHorseEntity::new(geyser_id, "minecraft:camel", AnimalFoodType::None),
            is_sitting: AtomicBool::new(false),
            has_dash_cooldown: AtomicBool::new(false),
            last_pose_tick: AtomicI64::new(0),
        };
        entity.init_camel();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            horse: AbstractHorseEntity::with_position(
                geyser_id,
                "minecraft:camel",
                position,
                AnimalFoodType::None,
            ),
            is_sitting: AtomicBool::new(false),
            has_dash_cooldown: AtomicBool::new(false),
            last_pose_tick: AtomicI64::new(0),
        };
        entity.init_camel();
        entity
    }

    /// Initialize camel metadata
    fn init_camel(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Camels are always tamed
        self.horse.animal.mob().base().set_flag(EntityFlag::Tamed, true);

        // Set container type for horse inventory
        self.horse.animal.mob().base().set_entity_data(
            ENTITY_DATA_CONTAINER_TYPE,
            EntityDataValue::Byte(CONTAINER_TYPE_HORSE),
        );
    }

    /// Set horse flags for camel
    ///
    /// Camels use a different flag handling than regular horses.
    pub fn set_horse_flags(&self, flags: u8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.horse.animal.mob().base().set_flag(EntityFlag::Eating, (flags & 0x10) == 0x10);
        self.horse.animal.mob().base().set_flag(EntityFlag::Standing, (flags & 0x20) == 0x20);

        // Horse flags
        let mut horse_flags = 0;
        if (flags & 0x40) == 0x40 {
            horse_flags |= 0x80; // Open mouth
        }
        if (flags & 0x10) == 0x10 && (flags & 0x40) != 0x40 {
            horse_flags |= 0x20; // Eating
        }

        self.horse.animal.mob().base().set_entity_data(
            ENTITY_DATA_HORSE_FLAGS,
            EntityDataValue::Int(horse_flags),
        );
    }

    /// Set sitting pose
    pub fn set_sitting(&self, sitting: bool) {
        self.is_sitting.store(sitting, Ordering::Relaxed);
        self.horse.animal.mob().base().set_flag(EntityFlag::Sitting, sitting);
    }

    /// Check if sitting
    pub fn is_sitting(&self) -> bool {
        self.is_sitting.load(Ordering::Relaxed)
    }

    /// Set dashing state
    ///
    /// Based on Java's setDashing(BooleanEntityMetadata).
    pub fn set_dashing(&self, dashing: bool) {
        if dashing {
            self.has_dash_cooldown.store(true, Ordering::Relaxed);
            self.horse.animal.mob().base().set_flag(EntityFlag::HasDashCooldown, true);
        } else {
            self.has_dash_cooldown.store(false, Ordering::Relaxed);
            self.horse.animal.mob().base().set_flag(EntityFlag::HasDashCooldown, false);
        }
    }

    /// Set last pose tick
    ///
    /// Based on Java's setLastPoseTick(LongEntityMetadata).
    pub fn set_last_pose_tick(&self, tick: i64) {
        self.last_pose_tick.store(tick, Ordering::Relaxed);
    }

    /// Get last pose tick
    pub fn last_pose_tick(&self) -> i64 {
        self.last_pose_tick.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.horse.build_entity_data()
    }
}

impl Leashable for CamelEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.horse.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.horse.leash_holder_bedrock_id()
    }
}

impl Entity for CamelEntity {
    fn base(&self) -> &EntityBase {
        self.horse.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:camel"
    }
}

/// Zombie Horse entity
///
/// Undead horse variant.
pub struct ZombieHorseEntity {
    /// The abstract horse this zombie horse wraps
    horse: AbstractHorseEntity,
}

impl ZombieHorseEntity {
    /// Create a new zombie horse entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            horse: AbstractHorseEntity::new(
                geyser_id,
                "minecraft:zombie_horse",
                AnimalFoodType::None,
            ),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            horse: AbstractHorseEntity::with_position(
                geyser_id,
                "minecraft:zombie_horse",
                position,
                AnimalFoodType::None,
            ),
        }
    }

    /// Set horse flags
    pub fn set_horse_flags(&self, flags: u8) {
        self.horse.set_horse_flags(flags);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.horse.build_entity_data()
    }
}

impl Leashable for ZombieHorseEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.horse.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.horse.leash_holder_bedrock_id()
    }
}

impl Entity for ZombieHorseEntity {
    fn base(&self) -> &EntityBase {
        self.horse.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:zombie_horse"
    }
}

/// Skeleton Horse entity
///
/// Undead horse variant that spawns from lightning.
pub struct SkeletonHorseEntity {
    /// The abstract horse this skeleton horse wraps
    horse: AbstractHorseEntity,
}

impl SkeletonHorseEntity {
    /// Create a new skeleton horse entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            horse: AbstractHorseEntity::new(
                geyser_id,
                "minecraft:skeleton_horse",
                AnimalFoodType::None,
            ),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            horse: AbstractHorseEntity::with_position(
                geyser_id,
                "minecraft:skeleton_horse",
                position,
                AnimalFoodType::None,
            ),
        }
    }

    /// Set horse flags
    pub fn set_horse_flags(&self, flags: u8) {
        self.horse.set_horse_flags(flags);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.horse.build_entity_data()
    }
}

impl Leashable for SkeletonHorseEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.horse.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.horse.leash_holder_bedrock_id()
    }
}

impl Entity for SkeletonHorseEntity {
    fn base(&self) -> &EntityBase {
        self.horse.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:skeleton_horse"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_horse_creation() {
        let horse = HorseEntity::new(123);
        assert_eq!(horse.geyser_id(), 123);
        assert_eq!(horse.bedrock_entity_type(), "minecraft:horse");
    }

    #[test]
    fn test_horse_variant() {
        let horse = HorseEntity::new(1);
        // Color 2 (dark brown), marking 3 (white dots)
        horse.set_horse_variant((3 << 8) | 2);

        let data = horse.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(2))
        ));
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_MARK_VARIANT),
            Some(EntityDataValue::Int(3))
        ));
    }

    #[test]
    fn test_horse_flags() {
        let horse = HorseEntity::new(1);
        // Tamed (0x02) + Saddled (0x04)
        horse.set_horse_flags(0x06);

        assert!(horse.horse.is_tamed());
    }

    #[test]
    fn test_donkey_creation() {
        let donkey = DonkeyEntity::new(123);
        assert_eq!(donkey.geyser_id(), 123);
        assert_eq!(donkey.bedrock_entity_type(), "minecraft:donkey");
    }

    #[test]
    fn test_mule_creation() {
        let mule = MuleEntity::new(123);
        assert_eq!(mule.geyser_id(), 123);
        assert_eq!(mule.bedrock_entity_type(), "minecraft:mule");
    }

    #[test]
    fn test_llama_creation() {
        let llama = LlamaEntity::new(123);
        assert_eq!(llama.geyser_id(), 123);
        assert_eq!(llama.bedrock_entity_type(), "minecraft:llama");
        assert_eq!(llama.strength(), 1);
    }

    #[test]
    fn test_llama_strength() {
        let llama = LlamaEntity::new(1);
        llama.set_strength(5);
        assert_eq!(llama.strength(), 5);

        let data = llama.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_STRENGTH),
            Some(EntityDataValue::Int(5))
        ));
    }

    #[test]
    fn test_trader_llama_creation() {
        let trader_llama = TraderLlamaEntity::new(123);
        assert_eq!(trader_llama.geyser_id(), 123);
        assert_eq!(trader_llama.bedrock_entity_type(), "minecraft:trader_llama");

        // Check mark variant is set to 1
        let data = trader_llama.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_MARK_VARIANT),
            Some(EntityDataValue::Int(1))
        ));
    }

    #[test]
    fn test_camel_creation() {
        let camel = CamelEntity::new(123);
        assert_eq!(camel.geyser_id(), 123);
        assert_eq!(camel.bedrock_entity_type(), "minecraft:camel");

        // Camel should always be tamed
        assert!(camel.horse.is_tamed());
    }

    #[test]
    fn test_camel_sitting() {
        let camel = CamelEntity::new(1);
        camel.set_sitting(true);
        assert!(camel.is_sitting());
        assert!(camel.horse.animal.mob().base().get_flag(EntityFlag::Sitting));
    }

    #[test]
    fn test_camel_dashing() {
        let camel = CamelEntity::new(1);
        camel.set_dashing(true);
        assert!(camel.horse.animal.mob().base().get_flag(EntityFlag::HasDashCooldown));
    }

    #[test]
    fn test_zombie_horse_creation() {
        let zombie_horse = ZombieHorseEntity::new(123);
        assert_eq!(zombie_horse.geyser_id(), 123);
        assert_eq!(zombie_horse.bedrock_entity_type(), "minecraft:zombie_horse");
    }

    #[test]
    fn test_skeleton_horse_creation() {
        let skeleton_horse = SkeletonHorseEntity::new(123);
        assert_eq!(skeleton_horse.geyser_id(), 123);
        assert_eq!(skeleton_horse.bedrock_entity_type(), "minecraft:skeleton_horse");
    }
}
