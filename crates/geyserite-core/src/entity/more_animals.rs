//! Additional animal entities
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/BeeEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/FoxEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/RabbitEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/SheepEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/GoatEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/PandaEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2; // EntityDataTypes.VARIANT

/// Entity data type ID for mark variant
const ENTITY_DATA_MARK_VARIANT: u32 = 26; // EntityDataTypes.MARK_VARIANT

/// Entity data type ID for color
const ENTITY_DATA_COLOR: u32 = 3; // EntityDataTypes.COLOR

/// Entity data type ID for goat horn count
const ENTITY_DATA_GOAT_HORN_COUNT: u32 = 118; // EntityDataTypes.GOAT_HORN_COUNT

/// Entity data type ID for eating counter
const ENTITY_DATA_EATING_COUNTER: u32 = 60; // EntityDataTypes.EATING_COUNTER

/// Entity data type ID for sitting amount
const ENTITY_DATA_SITTING_AMOUNT: u32 = 61; // EntityDataTypes.SITTING_AMOUNT

/// Entity data type ID for sitting amount previous
const ENTITY_DATA_SITTING_AMOUNT_PREVIOUS: u32 = 62; // EntityDataTypes.SITTING_AMOUNT_PREVIOUS

/// Bee entity
///
/// Bees are flying insects that pollinate flowers and produce honey.
pub struct BeeEntity {
    /// The animal entity this bee wraps
    animal: AnimalEntity,
    /// Whether the bee has nectar
    has_nectar: AtomicBool,
}

impl BeeEntity {
    /// Create a new bee entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:bee", AnimalFoodType::None),
            has_nectar: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(geyser_id, "minecraft:bee", position, AnimalFoodType::None),
            has_nectar: AtomicBool::new(false),
        }
    }

    /// Set bee flags from Java metadata
    ///
    /// Based on Java's setBeeFlags(ByteEntityMetadata).
    /// Bit 1: Is stinging
    /// Bit 2: Has stung
    /// Bit 3: Has nectar
    pub fn set_bee_flags(&self, flags: u8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Has stung - mark variant
        let has_stung = (flags & 0x04) == 0x04;
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_MARK_VARIANT,
            EntityDataValue::Int(if has_stung { 1 } else { 0 }),
        );

        // Has nectar
        self.has_nectar.store((flags & 0x08) == 0x08, Ordering::Relaxed);
    }

    /// Set anger time
    ///
    /// Based on Java's setAngerTime(LongEntityMetadata).
    pub fn set_anger_time(&self, anger_time: i64, world_ticks: i64) {
        let angry = anger_time > 0 && (anger_time - world_ticks) > 0;
        self.animal.mob().base().set_flag(EntityFlag::Angry, angry);
    }

    /// Check if bee has nectar
    pub fn has_nectar(&self) -> bool {
        self.has_nectar.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for BeeEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for BeeEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:bee"
    }
}

/// Fox entity
///
/// Foxes are nocturnal animals that can hold items.
pub struct FoxEntity {
    /// The animal entity this fox wraps
    animal: AnimalEntity,
}

impl FoxEntity {
    /// Create a new fox entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:fox", AnimalFoodType::SweetBerries),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(geyser_id, "minecraft:fox", position, AnimalFoodType::SweetBerries),
        }
    }

    /// Set fox variant
    ///
    /// Based on Java's setFoxVariant(IntEntityMetadata).
    /// 0 = red, 1 = snow
    pub fn set_fox_variant(&self, variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant),
        );
    }

    /// Set fox flags from Java metadata
    ///
    /// Based on Java's setFoxFlags(ByteEntityMetadata).
    pub fn set_fox_flags(&self, flags: u8) {
        self.animal.mob().base().set_flag(EntityFlag::Sitting, (flags & 0x01) == 0x01);
        self.animal.mob().base().set_flag(EntityFlag::Sneaking, (flags & 0x04) == 0x04);
        self.animal.mob().base().set_flag(EntityFlag::Interested, (flags & 0x08) == 0x08);
        self.animal.mob().base().set_flag(EntityFlag::Sleeping, (flags & 0x20) == 0x20);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for FoxEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for FoxEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:fox"
    }
}

/// Rabbit entity
///
/// Rabbits are small animals with multiple variants.
pub struct RabbitEntity {
    /// The animal entity this rabbit wraps
    animal: AnimalEntity,
    /// Whether this is the killer bunny
    is_killer_bunny: AtomicBool,
}

impl RabbitEntity {
    /// Create a new rabbit entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:rabbit", AnimalFoodType::None),
            is_killer_bunny: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(geyser_id, "minecraft:rabbit", position, AnimalFoodType::None),
            is_killer_bunny: AtomicBool::new(false),
        }
    }

    /// Set rabbit variant
    ///
    /// Based on Java's setRabbitVariant(IntEntityMetadata).
    /// Variant 99 is the killer bunny (Java only).
    pub fn set_rabbit_variant(&self, variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let is_killer = variant == 99;
        self.is_killer_bunny.store(is_killer, Ordering::Relaxed);

        // Change the killer bunny to display as white since it only exists on Java Edition
        let bedrock_variant = if is_killer { 1 } else { variant };

        // Allow the resource pack to adjust to the killer bunny
        self.animal.mob().base().set_flag(EntityFlag::Bribed, is_killer);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(bedrock_variant),
        );
    }

    /// Check if this is the killer bunny
    pub fn is_killer_bunny(&self) -> bool {
        self.is_killer_bunny.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for RabbitEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for RabbitEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:rabbit"
    }
}

/// Sheep entity
///
/// Sheep are farm animals that can be sheared for wool.
pub struct SheepEntity {
    /// The animal entity this sheep wraps
    animal: AnimalEntity,
    /// Wool color (0-15)
    color: AtomicU8,
}

impl SheepEntity {
    /// Create a new sheep entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:sheep", AnimalFoodType::Wheat),
            color: AtomicU8::new(0),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(geyser_id, "minecraft:sheep", position, AnimalFoodType::Wheat),
            color: AtomicU8::new(0),
        }
    }

    /// Set sheep flags from Java metadata
    ///
    /// Based on Java's setSheepFlags(ByteEntityMetadata).
    /// Lower 4 bits: color
    /// Bit 4: sheared
    pub fn set_sheep_flags(&self, flags: u8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.animal.mob().base().set_flag(EntityFlag::Sheared, (flags & 0x10) == 0x10);
        let color = flags & 0x0F;
        self.color.store(color, Ordering::Relaxed);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_COLOR,
            EntityDataValue::Byte(color as i8),
        );
    }

    /// Get wool color
    pub fn color(&self) -> u8 {
        self.color.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for SheepEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for SheepEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:sheep"
    }
}

/// Goat entity
///
/// Goats are mountain animals that can ram and have horns.
pub struct GoatEntity {
    /// The animal entity this goat wraps
    animal: AnimalEntity,
    /// Whether this is a screamer goat
    is_screamer: AtomicBool,
    /// Whether the goat has left horn
    has_left_horn: AtomicBool,
    /// Whether the goat has right horn
    has_right_horn: AtomicBool,
}

impl GoatEntity {
    /// Create a new goat entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:goat", AnimalFoodType::Wheat),
            is_screamer: AtomicBool::new(false),
            has_left_horn: AtomicBool::new(true),
            has_right_horn: AtomicBool::new(true),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(geyser_id, "minecraft:goat", position, AnimalFoodType::Wheat),
            is_screamer: AtomicBool::new(false),
            has_left_horn: AtomicBool::new(true),
            has_right_horn: AtomicBool::new(true),
        }
    }

    /// Set screamer status
    ///
    /// Based on Java's setScreamer(BooleanEntityMetadata).
    /// Note: Screamer metadata is not used in Bedrock, only affects milk sound.
    pub fn set_screamer(&self, screamer: bool) {
        self.is_screamer.store(screamer, Ordering::Relaxed);
    }

    /// Check if this is a screamer goat
    pub fn is_screamer(&self) -> bool {
        self.is_screamer.load(Ordering::Relaxed)
    }

    /// Set whether goat has left horn
    ///
    /// Based on Java's setHasLeftHorn(BooleanEntityMetadata).
    pub fn set_has_left_horn(&self, has_horn: bool) {
        self.has_left_horn.store(has_horn, Ordering::Relaxed);
        self.update_horn_count();
    }

    /// Set whether goat has right horn
    ///
    /// Based on Java's setHasRightHorn(BooleanEntityMetadata).
    pub fn set_has_right_horn(&self, has_horn: bool) {
        self.has_right_horn.store(has_horn, Ordering::Relaxed);
        self.update_horn_count();
    }

    /// Update the horn count entity data
    fn update_horn_count(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let left = if self.has_left_horn.load(Ordering::Relaxed) { 1 } else { 0 };
        let right = if self.has_right_horn.load(Ordering::Relaxed) { 1 } else { 0 };
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_GOAT_HORN_COUNT,
            EntityDataValue::Int(left + right),
        );
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for GoatEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for GoatEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:goat"
    }
}

/// Panda gene types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PandaGene {
    Normal = 0,
    Lazy = 1,
    Worried = 2,
    Playful = 3,
    Brown = 4,
    Weak = 5,
    Aggressive = 6,
}

impl PandaGene {
    /// Create gene from ID
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::Normal,
            1 => Self::Lazy,
            2 => Self::Worried,
            3 => Self::Playful,
            4 => Self::Brown,
            5 => Self::Weak,
            6 => Self::Aggressive,
            _ => Self::Normal,
        }
    }

    /// Check if gene is recessive
    pub fn is_recessive(&self) -> bool {
        matches!(self, Self::Brown | Self::Weak)
    }
}

/// Panda entity
///
/// Pandas are rare animals with different personalities based on genes.
pub struct PandaEntity {
    /// The animal entity this panda wraps
    animal: AnimalEntity,
    /// Main gene
    main_gene: parking_lot::RwLock<PandaGene>,
    /// Hidden gene
    hidden_gene: parking_lot::RwLock<PandaGene>,
}

impl PandaEntity {
    /// Create a new panda entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:panda", AnimalFoodType::Bamboo),
            main_gene: parking_lot::RwLock::new(PandaGene::Normal),
            hidden_gene: parking_lot::RwLock::new(PandaGene::Normal),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(geyser_id, "minecraft:panda", position, AnimalFoodType::Bamboo),
            main_gene: parking_lot::RwLock::new(PandaGene::Normal),
            hidden_gene: parking_lot::RwLock::new(PandaGene::Normal),
        }
    }

    /// Set eating counter
    ///
    /// Based on Java's setEatingCounter(IntEntityMetadata).
    pub fn set_eating_counter(&self, count: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.animal.mob().base().set_flag(EntityFlag::Eating, count > 0);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_EATING_COUNTER,
            EntityDataValue::Int(count),
        );
    }

    /// Set main gene
    ///
    /// Based on Java's setMainGene(ByteEntityMetadata).
    pub fn set_main_gene(&self, gene_id: i32) {
        *self.main_gene.write() = PandaGene::from_id(gene_id);
        self.update_appearance();
    }

    /// Set hidden gene
    ///
    /// Based on Java's setHiddenGene(ByteEntityMetadata).
    pub fn set_hidden_gene(&self, gene_id: i32) {
        *self.hidden_gene.write() = PandaGene::from_id(gene_id);
        self.update_appearance();
    }

    /// Set panda flags
    ///
    /// Based on Java's setPandaFlags(ByteEntityMetadata).
    pub fn set_panda_flags(&self, flags: u8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.animal.mob().base().set_flag(EntityFlag::Sneezing, (flags & 0x02) == 0x02);
        self.animal.mob().base().set_flag(EntityFlag::Rolling, (flags & 0x04) == 0x04);

        let sitting = (flags & 0x08) == 0x08;
        self.animal.mob().base().set_flag(EntityFlag::Sitting, sitting);
        // Required to put these both for sitting to actually show
        let sitting_amount = if sitting { 1.0 } else { 0.0 };
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_SITTING_AMOUNT,
            EntityDataValue::Float(sitting_amount),
        );
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_SITTING_AMOUNT_PREVIOUS,
            EntityDataValue::Float(sitting_amount),
        );

        self.animal.mob().base().set_flag(EntityFlag::LayingDown, (flags & 0x10) == 0x10);
    }

    /// Update the panda's appearance based on genes
    fn update_appearance(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let main = *self.main_gene.read();
        let hidden = *self.hidden_gene.read();

        let variant = if main.is_recessive() {
            if main == hidden {
                // Main and hidden genes match; this is what the panda looks like
                main as i32
            } else {
                // Genes have no effect on appearance
                PandaGene::Normal as i32
            }
        } else {
            // No need to worry about hidden gene
            main as i32
        };

        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant),
        );
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for PandaEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false // Pandas cannot be leashed
    }
}

impl Entity for PandaEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:panda"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_bee_creation() {
        let bee = BeeEntity::new(123);
        assert_eq!(bee.geyser_id(), 123);
        assert_eq!(bee.bedrock_entity_type(), "minecraft:bee");
    }

    #[test]
    fn test_bee_flags() {
        let bee = BeeEntity::new(1);

        // Test nectar flag
        bee.set_bee_flags(0x08);
        assert!(bee.has_nectar());

        // Test has stung
        bee.set_bee_flags(0x04);
        let data = bee.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_MARK_VARIANT),
            Some(EntityDataValue::Int(1))
        ));
    }

    #[test]
    fn test_fox_creation() {
        let fox = FoxEntity::new(123);
        assert_eq!(fox.geyser_id(), 123);
        assert_eq!(fox.bedrock_entity_type(), "minecraft:fox");
    }

    #[test]
    fn test_fox_flags() {
        let fox = FoxEntity::new(1);
        fox.set_fox_flags(0x01 | 0x20); // Sitting and sleeping
        assert!(fox.animal.mob().base().get_flag(EntityFlag::Sitting));
        assert!(fox.animal.mob().base().get_flag(EntityFlag::Sleeping));
    }

    #[test]
    fn test_rabbit_creation() {
        let rabbit = RabbitEntity::new(123);
        assert_eq!(rabbit.geyser_id(), 123);
        assert_eq!(rabbit.bedrock_entity_type(), "minecraft:rabbit");
    }

    #[test]
    fn test_rabbit_killer_bunny() {
        let rabbit = RabbitEntity::new(1);
        rabbit.set_rabbit_variant(99);
        assert!(rabbit.is_killer_bunny());
        assert!(rabbit.animal.mob().base().get_flag(EntityFlag::Bribed));
    }

    #[test]
    fn test_sheep_creation() {
        let sheep = SheepEntity::new(123);
        assert_eq!(sheep.geyser_id(), 123);
        assert_eq!(sheep.bedrock_entity_type(), "minecraft:sheep");
    }

    #[test]
    fn test_sheep_flags() {
        let sheep = SheepEntity::new(1);
        sheep.set_sheep_flags(0x15); // Sheared (0x10) + red color (0x05)
        assert!(sheep.animal.mob().base().get_flag(EntityFlag::Sheared));
        assert_eq!(sheep.color(), 5);
    }

    #[test]
    fn test_goat_creation() {
        let goat = GoatEntity::new(123);
        assert_eq!(goat.geyser_id(), 123);
        assert_eq!(goat.bedrock_entity_type(), "minecraft:goat");
    }

    #[test]
    fn test_goat_horns() {
        let goat = GoatEntity::new(1);
        goat.set_has_left_horn(true);
        goat.set_has_right_horn(false);

        let data = goat.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_GOAT_HORN_COUNT),
            Some(EntityDataValue::Int(1))
        ));
    }

    #[test]
    fn test_panda_creation() {
        let panda = PandaEntity::new(123);
        assert_eq!(panda.geyser_id(), 123);
        assert_eq!(panda.bedrock_entity_type(), "minecraft:panda");
        assert!(!panda.can_be_leashed());
    }

    #[test]
    fn test_panda_genes() {
        let panda = PandaEntity::new(1);

        // Normal gene
        panda.set_main_gene(0);
        let data = panda.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(0))
        ));

        // Brown gene (recessive) - needs matching hidden gene
        panda.set_main_gene(4);
        panda.set_hidden_gene(4);
        let data = panda.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(4))
        ));
    }

    #[test]
    fn test_panda_flags() {
        let panda = PandaEntity::new(1);
        panda.set_panda_flags(0x08); // Sitting
        assert!(panda.animal.mob().base().get_flag(EntityFlag::Sitting));
    }
}
