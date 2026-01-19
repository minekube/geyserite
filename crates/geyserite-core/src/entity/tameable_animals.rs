//! Tameable animal entities
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/tameable/TameableEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/tameable/CatEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/tameable/WolfEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/tameable/ParrotEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/tameable

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU8, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;

/// Entity data type IDs for Bedrock metadata.
///
/// These constants map to Bedrock's EntityDataTypes:
/// - VARIANT (2): Used for entity visual variants (cat type, wolf type, etc.)
/// - COLOR (3): Used for entity colors (collar color for tamed animals)
/// - OWNER_EID (6): The Bedrock entity ID of the owner for tamed entities
///
/// Note: OWNER_EID is currently marked dead_code as the owner lookup logic
/// requires the entity cache to resolve Java UUIDs to Bedrock entity IDs,
/// which will be fully wired up when the session entity cache is complete.
const ENTITY_DATA_VARIANT: u32 = 2;
const ENTITY_DATA_COLOR: u32 = 3;
#[allow(dead_code)]
const ENTITY_DATA_OWNER_EID: u32 = 6;

/// Cat variant types (ordered by Bedrock ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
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
    /// Get variant from ID
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(CatVariant::White),
            1 => Some(CatVariant::Black),
            2 => Some(CatVariant::Red),
            3 => Some(CatVariant::Siamese),
            4 => Some(CatVariant::BritishShorthair),
            5 => Some(CatVariant::Calico),
            6 => Some(CatVariant::Persian),
            7 => Some(CatVariant::Ragdoll),
            8 => Some(CatVariant::Tabby),
            9 => Some(CatVariant::AllBlack),
            10 => Some(CatVariant::Jellie),
            _ => None,
        }
    }
}

/// Wolf variant types (ordered by Bedrock ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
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
    /// Get variant from ID
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(WolfVariant::Pale),
            1 => Some(WolfVariant::Ashen),
            2 => Some(WolfVariant::Black),
            3 => Some(WolfVariant::Chestnut),
            4 => Some(WolfVariant::Rusty),
            5 => Some(WolfVariant::Snowy),
            6 => Some(WolfVariant::Spotted),
            7 => Some(WolfVariant::Striped),
            8 => Some(WolfVariant::Woods),
            _ => None,
        }
    }
}

/// Cat entity
///
/// Cats are tameable animals that can be tamed with fish.
pub struct CatEntity {
    /// The animal entity this cat wraps
    animal: AnimalEntity,
    /// Collar color (default: red = 14)
    collar_color: AtomicU8,
    /// Owner Bedrock entity ID
    owner_bedrock_id: AtomicI64,
    /// Current variant
    variant: AtomicI32,
    /// Is resting
    is_resting: AtomicBool,
}

impl CatEntity {
    /// Default collar color (red)
    pub const DEFAULT_COLLAR_COLOR: u8 = 14;

    /// Create a new cat entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:cat", AnimalFoodType::CatFood),
            collar_color: AtomicU8::new(Self::DEFAULT_COLLAR_COLOR),
            owner_bedrock_id: AtomicI64::new(0),
            variant: AtomicI32::new(1), // Default: black
            is_resting: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:cat",
                position,
                AnimalFoodType::CatFood,
            ),
            collar_color: AtomicU8::new(Self::DEFAULT_COLLAR_COLOR),
            owner_bedrock_id: AtomicI64::new(0),
            variant: AtomicI32::new(1),
            is_resting: AtomicBool::new(false),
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
    pub fn variant(&self) -> CatVariant {
        CatVariant::from_id(self.variant.load(Ordering::Relaxed)).unwrap_or(CatVariant::Black)
    }

    /// Set collar color
    pub fn set_collar_color(&self, color: u8) {
        self.collar_color.store(color, Ordering::Relaxed);
        self.update_collar_color();
    }

    /// Update collar color in metadata (only if tamed)
    fn update_collar_color(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;
        if self.animal.mob().base().get_flag(EntityFlag::Tamed) {
            let color = self.collar_color.load(Ordering::Relaxed);
            self.animal.mob().base().set_entity_data(
                ENTITY_DATA_COLOR,
                EntityDataValue::Byte(color as i8),
            );
        }
    }

    /// Set resting state
    pub fn set_resting(&self, resting: bool) {
        self.is_resting.store(resting, Ordering::Relaxed);
        self.animal.mob().base().set_flag(EntityFlag::Resting, resting);
    }

    /// Set owner Bedrock entity ID
    pub fn set_owner_bedrock_id(&self, id: i64) {
        self.owner_bedrock_id.store(id, Ordering::Relaxed);
    }

    /// Get owner Bedrock entity ID
    pub fn owner_bedrock_id(&self) -> i64 {
        self.owner_bedrock_id.load(Ordering::Relaxed)
    }

    /// Get adult size
    pub fn adult_size(&self) -> f32 {
        0.8
    }

    /// Get baby size
    pub fn baby_size(&self) -> f32 {
        0.4
    }
}

impl Leashable for CatEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for CatEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:cat"
    }
}

/// Wolf entity
///
/// Wolves are tameable animals that can be tamed with bones.
pub struct WolfEntity {
    /// The animal entity this wolf wraps
    animal: AnimalEntity,
    /// Collar color (default: red = 14)
    collar_color: AtomicU8,
    /// Owner Bedrock entity ID
    owner_bedrock_id: AtomicI64,
    /// Current variant
    variant: AtomicI32,
    /// Is angry
    is_angry: AtomicBool,
}

impl WolfEntity {
    /// Default collar color (red)
    pub const DEFAULT_COLLAR_COLOR: u8 = 14;

    /// Create a new wolf entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:wolf", AnimalFoodType::WolfFood),
            collar_color: AtomicU8::new(Self::DEFAULT_COLLAR_COLOR),
            owner_bedrock_id: AtomicI64::new(0),
            variant: AtomicI32::new(0), // Default: pale
            is_angry: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:wolf",
                position,
                AnimalFoodType::WolfFood,
            ),
            collar_color: AtomicU8::new(Self::DEFAULT_COLLAR_COLOR),
            owner_bedrock_id: AtomicI64::new(0),
            variant: AtomicI32::new(0),
            is_angry: AtomicBool::new(false),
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
    pub fn variant(&self) -> WolfVariant {
        WolfVariant::from_id(self.variant.load(Ordering::Relaxed)).unwrap_or(WolfVariant::Pale)
    }

    /// Set collar color
    pub fn set_collar_color(&self, color: u8) {
        self.collar_color.store(color, Ordering::Relaxed);
        if !self.is_angry.load(Ordering::Relaxed) && self.animal.mob().base().get_flag(EntityFlag::Tamed) {
            self.update_collar_color();
        }
    }

    /// Update collar color in metadata
    ///
    /// Sets the COLOR entity data for the wolf collar. The owner entity ID
    /// is set separately via set_owner_bedrock_id() when the taming relationship
    /// is established through entity metadata updates.
    fn update_collar_color(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;
        let color = self.collar_color.load(Ordering::Relaxed);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_COLOR,
            EntityDataValue::Byte(color as i8),
        );
    }

    /// Set anger time (converts to angry flag)
    pub fn set_anger_time(&self, anger_time: i64, world_ticks: i64) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let angry = anger_time > 0 && (anger_time - world_ticks) > 0;
        self.is_angry.store(angry, Ordering::Relaxed);
        self.animal.mob().base().set_flag(EntityFlag::Angry, angry);
        
        // When angry, color should be 0; otherwise collar color
        let color = if angry { 0 } else { self.collar_color.load(Ordering::Relaxed) };
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_COLOR,
            EntityDataValue::Byte(color as i8),
        );
    }

    /// Check if angry
    pub fn is_angry(&self) -> bool {
        self.is_angry.load(Ordering::Relaxed)
    }

    /// Set owner Bedrock entity ID
    pub fn set_owner_bedrock_id(&self, id: i64) {
        self.owner_bedrock_id.store(id, Ordering::Relaxed);
    }

    /// Get owner Bedrock entity ID
    pub fn owner_bedrock_id(&self) -> i64 {
        self.owner_bedrock_id.load(Ordering::Relaxed)
    }

    /// Wolves cannot be leashed when angry
    pub fn can_be_leashed(&self) -> bool {
        !self.is_angry.load(Ordering::Relaxed)
    }
}

impl Leashable for WolfEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for WolfEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:wolf"
    }
}

/// Parrot entity
///
/// Parrots are tameable flying animals.
pub struct ParrotEntity {
    /// The animal entity this parrot wraps
    animal: AnimalEntity,
    /// Owner Bedrock entity ID
    owner_bedrock_id: AtomicI64,
    /// Current variant
    variant: AtomicI32,
}

impl ParrotEntity {
    /// Create a new parrot entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:parrot", AnimalFoodType::Seeds),
            owner_bedrock_id: AtomicI64::new(0),
            variant: AtomicI32::new(0),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:parrot",
                position,
                AnimalFoodType::Seeds,
            ),
            owner_bedrock_id: AtomicI64::new(0),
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

    /// Set owner Bedrock entity ID
    pub fn set_owner_bedrock_id(&self, id: i64) {
        self.owner_bedrock_id.store(id, Ordering::Relaxed);
    }

    /// Get owner Bedrock entity ID
    pub fn owner_bedrock_id(&self) -> i64 {
        self.owner_bedrock_id.load(Ordering::Relaxed)
    }
}

impl Leashable for ParrotEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for ParrotEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:parrot"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cat_variant() {
        assert_eq!(CatVariant::from_id(0), Some(CatVariant::White));
        assert_eq!(CatVariant::from_id(1), Some(CatVariant::Black));
        assert_eq!(CatVariant::from_id(10), Some(CatVariant::Jellie));
        assert_eq!(CatVariant::from_id(11), None);
    }

    #[test]
    fn test_wolf_variant() {
        assert_eq!(WolfVariant::from_id(0), Some(WolfVariant::Pale));
        assert_eq!(WolfVariant::from_id(8), Some(WolfVariant::Woods));
        assert_eq!(WolfVariant::from_id(9), None);
    }

    #[test]
    fn test_cat_default_values() {
        let cat = CatEntity::new(1);
        assert_eq!(cat.variant(), CatVariant::Black);
    }

    #[test]
    fn test_wolf_default_values() {
        let wolf = WolfEntity::new(1);
        assert_eq!(wolf.variant(), WolfVariant::Pale);
        assert!(!wolf.is_angry());
    }

    #[test]
    fn test_wolf_can_be_leashed() {
        let wolf = WolfEntity::new(1);
        assert!(wolf.can_be_leashed());
        wolf.is_angry.store(true, Ordering::Relaxed);
        assert!(!wolf.can_be_leashed());
    }
}
