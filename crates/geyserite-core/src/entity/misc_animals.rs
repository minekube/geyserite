//! Miscellaneous animal entities
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/GoatEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/MooshroomEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/SnifferEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/StriderEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/HappyGhastEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2;
/// Entity data type ID for goat horn count
const ENTITY_DATA_GOAT_HORN_COUNT: u32 = 118;

/// Goat entity
///
/// Goats are mountain animals that can be milked and may scream.
pub struct GoatEntity {
    /// The animal entity this goat wraps
    animal: AnimalEntity,
    /// Is this goat a screamer
    is_screamer: AtomicBool,
    /// Has left horn
    has_left_horn: AtomicBool,
    /// Has right horn
    has_right_horn: AtomicBool,
}

impl GoatEntity {
    /// Long jumping height
    pub const LONG_JUMPING_HEIGHT: f32 = 1.3 * 0.7;
    /// Long jumping width
    pub const LONG_JUMPING_WIDTH: f32 = 0.9 * 0.7;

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
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:goat",
                position,
                AnimalFoodType::Wheat,
            ),
            is_screamer: AtomicBool::new(false),
            has_left_horn: AtomicBool::new(true),
            has_right_horn: AtomicBool::new(true),
        }
    }

    /// Set screamer state (not used in Bedrock visually, but affects sounds)
    pub fn set_screamer(&self, screamer: bool) {
        self.is_screamer.store(screamer, Ordering::Relaxed);
    }

    /// Check if screamer
    pub fn is_screamer(&self) -> bool {
        self.is_screamer.load(Ordering::Relaxed)
    }

    /// Set whether goat has left horn
    pub fn set_has_left_horn(&self, has: bool) {
        self.has_left_horn.store(has, Ordering::Relaxed);
        self.update_horn_count();
    }

    /// Set whether goat has right horn
    pub fn set_has_right_horn(&self, has: bool) {
        self.has_right_horn.store(has, Ordering::Relaxed);
        self.update_horn_count();
    }

    /// Update horn count metadata
    fn update_horn_count(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        let left = self.has_left_horn.load(Ordering::Relaxed);
        let right = self.has_right_horn.load(Ordering::Relaxed);
        let count = (if left { 1 } else { 0 }) + (if right { 1 } else { 0 });
        
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_GOAT_HORN_COUNT,
            EntityDataValue::Int(count),
        );
    }

    /// Get horn count
    pub fn horn_count(&self) -> i32 {
        let left = self.has_left_horn.load(Ordering::Relaxed);
        let right = self.has_right_horn.load(Ordering::Relaxed);
        (if left { 1 } else { 0 }) + (if right { 1 } else { 0 })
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

/// Mooshroom entity
///
/// Mooshrooms are cows covered in mushrooms.
pub struct MooshroomEntity {
    /// The animal entity this mooshroom wraps
    animal: AnimalEntity,
    /// Is this a brown mooshroom
    is_brown: AtomicBool,
}

impl MooshroomEntity {
    /// Create a new mooshroom entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:mooshroom", AnimalFoodType::Wheat),
            is_brown: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:mooshroom",
                position,
                AnimalFoodType::Wheat,
            ),
            is_brown: AtomicBool::new(false),
        }
    }

    /// Set mooshroom variant (0 = red, 1 = brown)
    pub fn set_variant(&self, variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;
        
        self.is_brown.store(variant == 1, Ordering::Relaxed);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant),
        );
    }

    /// Check if this is a brown mooshroom
    pub fn is_brown(&self) -> bool {
        self.is_brown.load(Ordering::Relaxed)
    }
}

impl Leashable for MooshroomEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for MooshroomEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:mooshroom"
    }
}

/// Sniffer entity
///
/// Sniffers are ancient creatures that can dig for seeds.
pub struct SnifferEntity {
    /// The animal entity this sniffer wraps
    animal: AnimalEntity,
    /// Dig ticks remaining
    dig_ticks: AtomicI32,
}

impl SnifferEntity {
    /// Digging height (reduced from normal)
    pub const DIGGING_HEIGHT: f32 = 1.75 - 0.4; // EntityDefinitions.SNIFFER.height() - 0.4
    /// Dig end tick
    pub const DIG_END: i32 = 120;
    /// Dig start tick
    pub const DIG_START: i32 = Self::DIG_END - 34;

    /// Create a new sniffer entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:sniffer", AnimalFoodType::SnifferFood),
            dig_ticks: AtomicI32::new(0),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:sniffer",
                position,
                AnimalFoodType::SnifferFood,
            ),
            dig_ticks: AtomicI32::new(0),
        }
    }

    /// Set sniffer state flags
    pub fn set_state_flags(
        &self,
        feeling_happy: bool,
        sniffing: bool,
        searching: bool,
        digging: bool,
        rising: bool,
    ) {
        let base = self.animal.mob().base();
        base.set_flag(EntityFlag::FeelingHappy, feeling_happy);
        base.set_flag(EntityFlag::Scenting, sniffing); // Java SNIFFING -> Bedrock SCENTING
        base.set_flag(EntityFlag::Searching, searching);
        base.set_flag(EntityFlag::Digging, digging);
        base.set_flag(EntityFlag::Rising, rising);

        // Track dig ticks
        if digging {
            self.dig_ticks.store(Self::DIG_END, Ordering::Relaxed);
        } else {
            self.dig_ticks.store(0, Ordering::Relaxed);
        }
    }

    /// Tick the sniffer (for dig particles)
    pub fn tick(&self) -> bool {
        let ticks = self.dig_ticks.load(Ordering::Relaxed);
        if ticks > 0 {
            let new_ticks = ticks - 1;
            self.dig_ticks.store(new_ticks, Ordering::Relaxed);
            // Return true if should spawn particles
            new_ticks < Self::DIG_START && new_ticks % 5 == 0
        } else {
            false
        }
    }
}

impl Leashable for SnifferEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for SnifferEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:sniffer"
    }
}

/// Strider entity
///
/// Striders are nether creatures that walk on lava.
pub struct StriderEntity {
    /// The animal entity this strider wraps
    animal: AnimalEntity,
    /// Is cold (shaking when not in lava)
    is_cold: AtomicBool,
}

impl StriderEntity {
    /// Create a new strider entity
    pub fn new(geyser_id: u64) -> Self {
        let entity = Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:strider", AnimalFoodType::StriderFood),
            is_cold: AtomicBool::new(false),
        };
        // Set fire immune flag
        entity.animal.mob().base().set_flag(EntityFlag::FireImmune, true);
        entity.animal.mob().base().set_flag(EntityFlag::Breathing, true);
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:strider",
                position,
                AnimalFoodType::StriderFood,
            ),
            is_cold: AtomicBool::new(false),
        };
        entity.animal.mob().base().set_flag(EntityFlag::FireImmune, true);
        entity.animal.mob().base().set_flag(EntityFlag::Breathing, true);
        entity
    }

    /// Set cold state
    pub fn set_cold(&self, cold: bool) {
        self.is_cold.store(cold, Ordering::Relaxed);
    }

    /// Check if cold
    pub fn is_cold(&self) -> bool {
        self.is_cold.load(Ordering::Relaxed)
    }

    /// Update metadata based on state
    pub fn update_metadata(&self, is_riding: bool, parent_shaking: bool) {
        let base = self.animal.mob().base();
        
        if is_riding {
            // When riding, copy parent's shaking state
            base.set_flag(EntityFlag::Breathing, !parent_shaking);
            base.set_flag(EntityFlag::Shaking, parent_shaking);
        } else {
            let cold = self.is_cold.load(Ordering::Relaxed);
            base.set_flag(EntityFlag::Breathing, !cold);
            base.set_flag(EntityFlag::Shaking, cold);
        }
    }

    /// Get vehicle speed multiplier based on cold state
    pub fn speed_multiplier(&self) -> f32 {
        if self.is_cold.load(Ordering::Relaxed) {
            0.35
        } else {
            0.55
        }
    }

    /// Matches Java: `StriderEntity.canWalkOnLava()` returns true.
    pub fn can_walk_on_lava(&self) -> bool {
        true
    }
}

impl Leashable for StriderEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for StriderEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:strider"
    }
}

/// Happy Ghast entity
///
/// Happy Ghasts are friendly rideable ghasts.
pub struct HappyGhastEntity {
    /// The animal entity this happy ghast wraps
    animal: AnimalEntity,
    /// Stays still (can't move)
    stays_still: AtomicBool,
}

impl HappyGhastEntity {
    /// X offsets for passenger seating
    pub const X_OFFSETS: [f32; 4] = [0.0, -1.7, 0.0, 1.7];
    /// Z offsets for passenger seating
    pub const Z_OFFSETS: [f32; 4] = [1.7, 0.0, -1.7, 0.0];

    /// Create a new happy ghast entity
    pub fn new(geyser_id: u64) -> Self {
        let entity = Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:happy_ghast", AnimalFoodType::None),
            stays_still: AtomicBool::new(false),
        };
        entity.init_flags();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:happy_ghast",
                position,
                AnimalFoodType::None,
            ),
            stays_still: AtomicBool::new(false),
        };
        entity.init_flags();
        entity
    }

    /// Initialize flags for happy ghast
    fn init_flags(&self) {
        let base = self.animal.mob().base();
        base.set_flag(EntityFlag::CanFly, true);
        base.set_flag(EntityFlag::CanWalk, true);
        base.set_flag(EntityFlag::Tamed, true);
        base.set_flag(EntityFlag::Collidable, true);
        base.set_flag(EntityFlag::WasdControlled, true);
        // Note: Some flags not yet in EntityFlag enum:
        // - BodyRotationAlwaysFollowsHead
        // - DoesServerAuthOnlyDismount
    }

    /// Set stays still state
    pub fn set_stays_still(&self, stays_still: bool) {
        self.stays_still.store(stays_still, Ordering::Relaxed);
    }

    /// Check if stays still
    pub fn stays_still(&self) -> bool {
        self.stays_still.load(Ordering::Relaxed)
    }

    /// Get baby size
    pub fn baby_size(&self) -> f32 {
        0.2375
    }

    /// Get adult size (slightly larger for better collision)
    pub fn adult_size(&self) -> f32 {
        1.001
    }
}

impl Leashable for HappyGhastEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for HappyGhastEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:happy_ghast"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_goat_horn_count() {
        let goat = GoatEntity::new(1);
        assert_eq!(goat.horn_count(), 2);
        goat.set_has_left_horn(false);
        assert_eq!(goat.horn_count(), 1);
        goat.set_has_right_horn(false);
        assert_eq!(goat.horn_count(), 0);
    }

    #[test]
    fn test_mooshroom_variant() {
        let mooshroom = MooshroomEntity::new(1);
        assert!(!mooshroom.is_brown());
        mooshroom.set_variant(1);
        assert!(mooshroom.is_brown());
    }

    #[test]
    fn test_strider_speed() {
        let strider = StriderEntity::new(1);
        assert!((strider.speed_multiplier() - 0.55).abs() < f32::EPSILON);
        strider.set_cold(true);
        assert!((strider.speed_multiplier() - 0.35).abs() < f32::EPSILON);
    }

    #[test]
    fn test_happy_ghast_offsets() {
        assert_eq!(HappyGhastEntity::X_OFFSETS.len(), 4);
        assert_eq!(HappyGhastEntity::Z_OFFSETS.len(), 4);
    }

    #[test]
    fn test_sniffer_tick() {
        let sniffer = SnifferEntity::new(1);
        sniffer.dig_ticks.store(90, Ordering::Relaxed);
        // Tick should return true when appropriate
        let should_particle = sniffer.tick();
        assert!(!should_particle); // 89 is not in range and not % 5
    }
}
