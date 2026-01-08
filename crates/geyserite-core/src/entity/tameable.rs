//! Tameable animal entities - pets that can be tamed and owned
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/tameable/TameableEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/tameable/WolfEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/tameable/CatEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/tameable/ParrotEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/tameable

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;

/// Entity data type ID for owner entity ID
const ENTITY_DATA_OWNER_EID: u32 = 5; // EntityDataTypes.OWNER_EID

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2; // EntityDataTypes.VARIANT

/// Entity data type ID for color
const ENTITY_DATA_COLOR: u32 = 3; // EntityDataTypes.COLOR

/// Wolf variants for Bedrock
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WolfVariant {
    Pale = 0,
    Ashen = 1,
    Black = 2,
    Chestnut = 3,
    Rusty = 4,
    Snowy = 5,
    Spotted = 6,
    Striped = 7,
    Woods = 8,
}

impl WolfVariant {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Pale,
            1 => Self::Ashen,
            2 => Self::Black,
            3 => Self::Chestnut,
            4 => Self::Rusty,
            5 => Self::Snowy,
            6 => Self::Spotted,
            7 => Self::Striped,
            8 => Self::Woods,
            _ => Self::Pale,
        }
    }
}

/// Cat variants for Bedrock
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatVariant {
    White = 0,
    Black = 1,
    Red = 2,
    Siamese = 3,
    BritishShorthair = 4,
    Calico = 5,
    Persian = 6,
    Ragdoll = 7,
    Tabby = 8,
    AllBlack = 9,
    Jellie = 10,
}

impl CatVariant {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::White,
            1 => Self::Black,
            2 => Self::Red,
            3 => Self::Siamese,
            4 => Self::BritishShorthair,
            5 => Self::Calico,
            6 => Self::Persian,
            7 => Self::Ragdoll,
            8 => Self::Tabby,
            9 => Self::AllBlack,
            10 => Self::Jellie,
            _ => Self::Black,
        }
    }
}

/// Base tameable entity
///
/// Tameable entities can be tamed by players and have an owner.
pub struct TameableEntity {
    /// The animal entity this tameable wraps
    animal: AnimalEntity,
    /// Owner bedrock entity ID (0 = no owner)
    owner_bedrock_id: AtomicI64,
}

impl TameableEntity {
    /// Create a new tameable entity
    pub fn new(geyser_id: u64, entity_type: &'static str, food_type: AnimalFoodType) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, entity_type, food_type),
            owner_bedrock_id: AtomicI64::new(0),
        }
    }

    /// Create with position
    pub fn with_position(
        geyser_id: u64,
        entity_type: &'static str,
        position: Vec3f,
        food_type: AnimalFoodType,
    ) -> Self {
        Self {
            animal: AnimalEntity::with_position(geyser_id, entity_type, position, food_type),
            owner_bedrock_id: AtomicI64::new(0),
        }
    }

    /// Get the underlying animal entity
    pub fn animal(&self) -> &AnimalEntity {
        &self.animal
    }

    /// Get owner bedrock ID
    pub fn owner_bedrock_id(&self) -> i64 {
        self.owner_bedrock_id.load(Ordering::Relaxed)
    }

    /// Set tameable flags from Java metadata
    ///
    /// Based on Java's setTameableFlags(ByteEntityMetadata).
    /// Bit 0: Sitting
    /// Bit 1: Angry
    /// Bit 2: Tamed
    pub fn set_tameable_flags(&self, flags: u8) {
        self.animal.mob().base().set_flag(EntityFlag::Sitting, (flags & 0x01) == 0x01);
        self.animal.mob().base().set_flag(EntityFlag::Angry, (flags & 0x02) == 0x02);
        self.animal.mob().base().set_flag(EntityFlag::Tamed, (flags & 0x04) == 0x04);
    }

    /// Set owner entity
    ///
    /// Based on Java's setOwner(EntityMetadata<Optional<UUID>, ?>).
    pub fn set_owner(&self, owner_bedrock_id: i64) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.owner_bedrock_id.store(owner_bedrock_id, Ordering::Relaxed);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_OWNER_EID,
            EntityDataValue::Long(owner_bedrock_id),
        );
    }

    /// Check if tamed
    pub fn is_tamed(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Tamed)
    }

    /// Check if sitting
    pub fn is_sitting(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Sitting)
    }

    /// Check if angry
    pub fn is_angry(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Angry)
    }
}

impl Leashable for TameableEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        true
    }
}

impl Entity for TameableEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.animal.mob().bedrock_entity_type()
    }
}

/// Wolf entity
///
/// Wolves are tameable animals that can be pets.
pub struct WolfEntity {
    /// The tameable entity this wolf wraps
    tameable: TameableEntity,
    /// Collar color (default 14 = red)
    collar_color: AtomicU8,
}

impl WolfEntity {
    /// Create a new wolf entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            tameable: TameableEntity::new(geyser_id, "minecraft:wolf", AnimalFoodType::WolfFood),
            collar_color: AtomicU8::new(14), // Red default
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            tameable: TameableEntity::with_position(
                geyser_id,
                "minecraft:wolf",
                position,
                AnimalFoodType::WolfFood,
            ),
            collar_color: AtomicU8::new(14),
        }
    }

    /// Set tameable flags
    ///
    /// Based on Java's setTameableFlags(ByteEntityMetadata).
    pub fn set_tameable_flags(&self, flags: u8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.tameable.set_tameable_flags(flags);

        // Reset wolf color
        if self.tameable.is_angry() {
            self.tameable.animal.mob().base().set_entity_data(
                ENTITY_DATA_COLOR,
                EntityDataValue::Byte(0),
            );
        } else if self.tameable.is_tamed() {
            self.update_collar_color();
        }
    }

    /// Set collar color
    ///
    /// Based on Java's setCollarColor(IntEntityMetadata).
    pub fn set_collar_color(&self, color: u8) {
        self.collar_color.store(color, Ordering::Relaxed);
        if !self.tameable.is_angry() && self.tameable.is_tamed() {
            self.update_collar_color();
        }
    }

    /// Update collar color in entity data
    fn update_collar_color(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let color = self.collar_color.load(Ordering::Relaxed);
        self.tameable.animal.mob().base().set_entity_data(
            ENTITY_DATA_COLOR,
            EntityDataValue::Byte(color as i8),
        );

        // If a color is set and there is no owner entity ID, set one.
        // Otherwise, the entire wolf is set to that color
        if self.tameable.owner_bedrock_id() == 0 {
            // Use the player's own ID as a fallback
            self.tameable.animal.mob().base().set_entity_data(
                ENTITY_DATA_OWNER_EID,
                EntityDataValue::Long(self.tameable.animal.mob().base().geyser_id() as i64),
            );
        }
    }

    /// Set wolf anger time
    ///
    /// Based on Java's setWolfAngerTime(LongEntityMetadata).
    pub fn set_wolf_anger_time(&self, anger_time: i64, world_ticks: i64) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let angry = anger_time > 0 && (anger_time - world_ticks) > 0;
        self.tameable.animal.mob().base().set_flag(EntityFlag::Angry, angry);

        let color = if angry {
            0
        } else {
            self.collar_color.load(Ordering::Relaxed) as i8
        };
        self.tameable.animal.mob().base().set_entity_data(
            ENTITY_DATA_COLOR,
            EntityDataValue::Byte(color),
        );
    }

    /// Set wolf variant
    ///
    /// Based on Java's setBedrockVariantId(int).
    pub fn set_variant(&self, variant: WolfVariant) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.tameable.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant as i32),
        );
    }

    /// Get collar color
    pub fn collar_color(&self) -> u8 {
        self.collar_color.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.tameable.animal.mob().base().build_entity_data()
    }
}

impl Leashable for WolfEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.tameable.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.tameable.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        // Wolves can only be leashed if not angry
        !self.tameable.is_angry()
    }
}

impl Entity for WolfEntity {
    fn base(&self) -> &EntityBase {
        self.tameable.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:wolf"
    }
}

/// Cat entity
///
/// Cats are tameable feline companions.
pub struct CatEntity {
    /// The tameable entity this cat wraps
    tameable: TameableEntity,
    /// Collar color (default 14 = red)
    collar_color: AtomicU8,
    /// Whether the cat is resting
    is_resting: AtomicBool,
}

impl CatEntity {
    /// Create a new cat entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            tameable: TameableEntity::new(geyser_id, "minecraft:cat", AnimalFoodType::CatFood),
            collar_color: AtomicU8::new(14), // Red default
            is_resting: AtomicBool::new(false),
        };
        entity.init_cat();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            tameable: TameableEntity::with_position(
                geyser_id,
                "minecraft:cat",
                position,
                AnimalFoodType::CatFood,
            ),
            collar_color: AtomicU8::new(14),
            is_resting: AtomicBool::new(false),
        };
        entity.init_cat();
        entity
    }

    /// Initialize cat metadata
    fn init_cat(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Default variant (black)
        self.tameable.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(1),
        );
    }

    /// Set tameable flags
    ///
    /// Based on Java's setTameableFlags(ByteEntityMetadata).
    pub fn set_tameable_flags(&self, flags: u8) {
        self.tameable.set_tameable_flags(flags);
        self.update_collar_color();
    }

    /// Set cat variant
    ///
    /// Based on Java's setBedrockVariantId(int).
    pub fn set_variant(&self, variant: CatVariant) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.tameable.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant as i32),
        );
    }

    /// Set resting state
    ///
    /// Based on Java's setResting(BooleanEntityMetadata).
    pub fn set_resting(&self, resting: bool) {
        self.is_resting.store(resting, Ordering::Relaxed);
        self.tameable.animal.mob().base().set_flag(EntityFlag::Resting, resting);
    }

    /// Set collar color
    ///
    /// Based on Java's setCollarColor(IntEntityMetadata).
    pub fn set_collar_color(&self, color: u8) {
        self.collar_color.store(color, Ordering::Relaxed);
        self.update_collar_color();
    }

    /// Update collar color in entity data
    fn update_collar_color(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Needed or else wild cats are a red color
        if self.tameable.is_tamed() {
            let color = self.collar_color.load(Ordering::Relaxed);
            self.tameable.animal.mob().base().set_entity_data(
                ENTITY_DATA_COLOR,
                EntityDataValue::Byte(color as i8),
            );
        }
    }

    /// Check if resting
    pub fn is_resting(&self) -> bool {
        self.is_resting.load(Ordering::Relaxed)
    }

    /// Get collar color
    pub fn collar_color(&self) -> u8 {
        self.collar_color.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.tameable.animal.mob().base().build_entity_data()
    }
}

impl Leashable for CatEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.tameable.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.tameable.leash_holder_bedrock_id()
    }
}

impl Entity for CatEntity {
    fn base(&self) -> &EntityBase {
        self.tameable.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:cat"
    }
}

/// Parrot entity
///
/// Parrots are flying tameable birds.
pub struct ParrotEntity {
    /// The tameable entity this parrot wraps
    tameable: TameableEntity,
}

impl ParrotEntity {
    /// Create a new parrot entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            tameable: TameableEntity::new(geyser_id, "minecraft:parrot", AnimalFoodType::Seeds),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            tameable: TameableEntity::with_position(
                geyser_id,
                "minecraft:parrot",
                position,
                AnimalFoodType::Seeds,
            ),
        }
    }

    /// Set tameable flags
    pub fn set_tameable_flags(&self, flags: u8) {
        self.tameable.set_tameable_flags(flags);
    }

    /// Set parrot variant (color)
    ///
    /// Based on Java's setVariant(IntEntityMetadata).
    /// 0 = red, 1 = blue, 2 = green, 3 = cyan, 4 = gray
    pub fn set_variant(&self, variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.tameable.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant),
        );
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.tameable.animal.mob().base().build_entity_data()
    }
}

impl Leashable for ParrotEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.tameable.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.tameable.leash_holder_bedrock_id()
    }
}

impl Entity for ParrotEntity {
    fn base(&self) -> &EntityBase {
        self.tameable.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:parrot"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_tameable_creation() {
        let tameable = TameableEntity::new(1, "minecraft:wolf", AnimalFoodType::WolfFood);
        assert_eq!(tameable.bedrock_entity_type(), "minecraft:wolf");
        assert_eq!(tameable.owner_bedrock_id(), 0);
        assert!(tameable.can_be_leashed());
    }

    #[test]
    fn test_tameable_flags() {
        let tameable = TameableEntity::new(1, "minecraft:wolf", AnimalFoodType::WolfFood);

        // Test sitting
        tameable.set_tameable_flags(0x01);
        assert!(tameable.is_sitting());

        // Test angry
        tameable.set_tameable_flags(0x02);
        assert!(tameable.is_angry());

        // Test tamed
        tameable.set_tameable_flags(0x04);
        assert!(tameable.is_tamed());
    }

    #[test]
    fn test_wolf_creation() {
        let wolf = WolfEntity::new(123);
        assert_eq!(wolf.geyser_id(), 123);
        assert_eq!(wolf.bedrock_entity_type(), "minecraft:wolf");
        assert_eq!(wolf.collar_color(), 14); // Red default
    }

    #[test]
    fn test_wolf_leashing() {
        let wolf = WolfEntity::new(1);

        // Not angry - can be leashed
        assert!(wolf.can_be_leashed());

        // Make angry
        wolf.tameable.animal.mob().base().set_flag(EntityFlag::Angry, true);
        assert!(!wolf.can_be_leashed());
    }

    #[test]
    fn test_wolf_collar_color() {
        let wolf = WolfEntity::new(1);

        // Set tamed
        wolf.set_tameable_flags(0x04);
        wolf.set_collar_color(5); // Lime

        assert_eq!(wolf.collar_color(), 5);

        let data = wolf.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_COLOR),
            Some(EntityDataValue::Byte(5))
        ));
    }

    #[test]
    fn test_wolf_variant() {
        let wolf = WolfEntity::new(1);
        wolf.set_variant(WolfVariant::Snowy);

        let data = wolf.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(5))
        ));
    }

    #[test]
    fn test_cat_creation() {
        let cat = CatEntity::new(123);
        assert_eq!(cat.geyser_id(), 123);
        assert_eq!(cat.bedrock_entity_type(), "minecraft:cat");
        assert_eq!(cat.collar_color(), 14);

        // Check default variant (black)
        let data = cat.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(1))
        ));
    }

    #[test]
    fn test_cat_resting() {
        let cat = CatEntity::new(1);
        cat.set_resting(true);
        assert!(cat.is_resting());
        assert!(cat.tameable.animal.mob().base().get_flag(EntityFlag::Resting));
    }

    #[test]
    fn test_cat_variant() {
        let cat = CatEntity::new(1);
        cat.set_variant(CatVariant::Siamese);

        let data = cat.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(3))
        ));
    }

    #[test]
    fn test_parrot_creation() {
        let parrot = ParrotEntity::new(123);
        assert_eq!(parrot.geyser_id(), 123);
        assert_eq!(parrot.bedrock_entity_type(), "minecraft:parrot");
    }

    #[test]
    fn test_parrot_variant() {
        let parrot = ParrotEntity::new(1);
        parrot.set_variant(2); // Green

        let data = parrot.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(2))
        ));
    }
}
