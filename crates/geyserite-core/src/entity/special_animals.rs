//! Special animal entities - Frog, Axolotl, Strider, Turtle, Sniffer
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/FrogEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/AxolotlEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/StriderEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/TurtleEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/SnifferEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::throwable::Tickable;

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2; // EntityDataTypes.VARIANT
/// Entity data type ID for target entity
const ENTITY_DATA_TARGET_EID: u32 = 5; // EntityDataTypes.TARGET_EID

/// Frog variant (ordered by Bedrock ID)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrogVariant {
    #[default]
    Temperate = 0,
    Cold = 1,
    Warm = 2,
}

impl FrogVariant {
    /// Convert from ordinal value
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Temperate,
            1 => Self::Cold,
            2 => Self::Warm,
            _ => Self::Temperate,
        }
    }
}

/// Frog pose states (mapped from Java Pose enum)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FrogPose {
    #[default]
    Standing,
    LongJumping,
    Croaking,
    UsingTongue,
}

/// Frog entity
///
/// Frogs are amphibians that can jump long distances and eat small entities.
pub struct FrogEntity {
    /// The animal entity this frog wraps
    animal: AnimalEntity,
    /// Current variant
    variant: parking_lot::RwLock<FrogVariant>,
    /// Tongue target entity ID (Bedrock runtime ID)
    tongue_target_id: AtomicI64,
}

impl FrogEntity {
    /// Create a new frog entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:frog", AnimalFoodType::FrogFood),
            variant: parking_lot::RwLock::new(FrogVariant::default()),
            tongue_target_id: AtomicI64::new(0),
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
            variant: parking_lot::RwLock::new(FrogVariant::default()),
            tongue_target_id: AtomicI64::new(0),
        }
    }

    /// Set frog pose (from Java Pose enum)
    ///
    /// Based on Java's setPose(Pose) override.
    pub fn set_pose(&self, pose: FrogPose) {
        self.animal.mob().base().set_flag(EntityFlag::JumpGoalJump, pose == FrogPose::LongJumping);
        self.animal.mob().base().set_flag(EntityFlag::Croaking, pose == FrogPose::Croaking);
        self.animal.mob().base().set_flag(EntityFlag::EatMob, pose == FrogPose::UsingTongue);
    }

    /// Set variant from Bedrock ID
    pub fn set_bedrock_variant_id(&self, bedrock_id: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        *self.variant.write() = FrogVariant::from_ordinal(bedrock_id);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(bedrock_id),
        );
    }

    /// Get current variant
    pub fn variant(&self) -> FrogVariant {
        *self.variant.read()
    }

    /// Set tongue target entity
    ///
    /// Based on Java's setTongueTarget(ObjectEntityMetadata<OptionalInt>).
    pub fn set_tongue_target(&self, bedrock_entity_id: Option<i64>) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let id = bedrock_entity_id.unwrap_or(0);
        self.tongue_target_id.store(id, Ordering::Relaxed);
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_TARGET_EID,
            EntityDataValue::Long(id),
        );
    }

    /// Get tongue target entity ID
    pub fn tongue_target_id(&self) -> i64 {
        self.tongue_target_id.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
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

/// Axolotl variant (remapped for Bedrock)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AxolotlVariant {
    #[default]
    Lucy = 0, // Pink
    Cyan = 1,
    Gold = 2,
    Wild = 3, // Brown
    Blue = 4,
}

impl AxolotlVariant {
    /// Convert from Java ordinal to Bedrock variant
    ///
    /// Java variant 1 (Wild/brown) maps to Bedrock 3.
    /// Java variant 3 (Cyan) maps to Bedrock 1.
    pub fn from_java_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Lucy,
            1 => Self::Wild,  // Java "Wild" (brown) -> Bedrock 3
            2 => Self::Gold,
            3 => Self::Cyan,  // Java cyan -> Bedrock 1
            4 => Self::Blue,
            _ => Self::Lucy,
        }
    }

    /// Get Bedrock variant ID
    pub fn to_bedrock_id(self) -> i32 {
        match self {
            Self::Lucy => 0,
            Self::Cyan => 1,
            Self::Gold => 2,
            Self::Wild => 3,
            Self::Blue => 4,
        }
    }
}

/// Axolotl entity
///
/// Axolotls are aquatic creatures that can be bucketed and play dead.
pub struct AxolotlEntity {
    /// The animal entity this axolotl wraps
    animal: AnimalEntity,
    /// Current variant
    variant: parking_lot::RwLock<AxolotlVariant>,
    /// Whether playing dead
    playing_dead: AtomicBool,
}

impl AxolotlEntity {
    /// Maximum air for axolotls (6000 ticks = 5 minutes)
    pub const MAX_AIR: i16 = 6000;

    /// Create a new axolotl entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:axolotl", AnimalFoodType::AxolotlFood),
            variant: parking_lot::RwLock::new(AxolotlVariant::default()),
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
            variant: parking_lot::RwLock::new(AxolotlVariant::default()),
            playing_dead: AtomicBool::new(false),
        }
    }

    /// Set variant from Java metadata
    ///
    /// Based on Java's setVariant(IntEntityMetadata).
    /// Remaps Java variant IDs to Bedrock variant IDs.
    pub fn set_variant(&self, java_variant: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let variant = AxolotlVariant::from_java_ordinal(java_variant);
        *self.variant.write() = variant;
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(variant.to_bedrock_id()),
        );
    }

    /// Get current variant
    pub fn variant(&self) -> AxolotlVariant {
        *self.variant.read()
    }

    /// Set playing dead state
    ///
    /// Based on Java's setPlayingDead(BooleanEntityMetadata).
    pub fn set_playing_dead(&self, playing_dead: bool) {
        self.playing_dead.store(playing_dead, Ordering::Relaxed);
        self.animal.mob().base().set_flag(EntityFlag::PlayingDead, playing_dead);
    }

    /// Check if playing dead
    pub fn is_playing_dead(&self) -> bool {
        self.playing_dead.load(Ordering::Relaxed)
    }

    /// Get maximum air for this entity
    pub fn max_air(&self) -> i16 {
        Self::MAX_AIR
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for AxolotlEntity {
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

impl Entity for AxolotlEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:axolotl"
    }
}

/// Strider entity
///
/// Striders are lava-walking creatures that can be saddled and ridden.
pub struct StriderEntity {
    /// The animal entity this strider wraps
    animal: AnimalEntity,
    /// Whether the strider is cold (not in lava)
    is_cold: AtomicBool,
    /// Current boost time remaining
    boost_time: AtomicI32,
    /// Maximum boost time
    max_boost_time: AtomicI32,
}

impl StriderEntity {
    /// Create a new strider entity
    pub fn new(geyser_id: u64) -> Self {
        let entity = Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:strider", AnimalFoodType::StriderFood),
            is_cold: AtomicBool::new(false),
            boost_time: AtomicI32::new(0),
            max_boost_time: AtomicI32::new(0),
        };
        // Striders are fire immune and breathe normally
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
            boost_time: AtomicI32::new(0),
            max_boost_time: AtomicI32::new(0),
        };
        entity.animal.mob().base().set_flag(EntityFlag::FireImmune, true);
        entity.animal.mob().base().set_flag(EntityFlag::Breathing, true);
        entity
    }

    /// Set cold state (when not in lava)
    ///
    /// Based on Java's setCold(BooleanEntityMetadata).
    pub fn set_cold(&self, is_cold: bool) {
        self.is_cold.store(is_cold, Ordering::Relaxed);
    }

    /// Check if cold
    pub fn is_cold(&self) -> bool {
        self.is_cold.load(Ordering::Relaxed)
    }

    /// Update bedrock metadata for cold/shaking state
    ///
    /// Based on Java's updateBedrockMetadata().
    pub fn update_bedrock_metadata(&self, parent_shaking: Option<bool>) {
        if self.animal.mob().base().get_flag(EntityFlag::Riding) {
            // When riding another entity, copy parent state
            let shaking = parent_shaking.unwrap_or(false);
            self.animal.mob().base().set_flag(EntityFlag::Breathing, !shaking);
            self.animal.mob().base().set_flag(EntityFlag::Shaking, shaking);
        } else {
            let cold = self.is_cold.load(Ordering::Relaxed);
            self.animal.mob().base().set_flag(EntityFlag::Breathing, !cold);
            self.animal.mob().base().set_flag(EntityFlag::Shaking, cold);
        }
    }

    /// Set saddled state
    pub fn set_saddled(&self, saddled: bool) {
        self.animal.mob().base().set_flag(EntityFlag::Saddled, saddled);
    }

    /// Check if saddled
    pub fn is_saddled(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Saddled)
    }

    /// Set boost from Java metadata
    ///
    /// Based on Java's setBoost(IntEntityMetadata).
    pub fn set_boost(&self, boost_time: i32) {
        self.boost_time.store(boost_time, Ordering::Relaxed);
        self.max_boost_time.store(boost_time, Ordering::Relaxed);
    }

    /// Tick the boost timer
    pub fn tick_boost(&self) {
        let current = self.boost_time.load(Ordering::Relaxed);
        if current > 0 {
            self.boost_time.store(current - 1, Ordering::Relaxed);
        }
    }

    /// Get current boost time
    pub fn boost_time(&self) -> i32 {
        self.boost_time.load(Ordering::Relaxed)
    }

    /// Get boost multiplier for speed calculation
    pub fn boost_multiplier(&self) -> f32 {
        let boost = self.boost_time.load(Ordering::Relaxed);
        let max = self.max_boost_time.load(Ordering::Relaxed);
        if max > 0 && boost > 0 {
            1.0 + 1.15 * (boost as f32 / max as f32)
        } else {
            1.0
        }
    }

    /// Get vehicle speed
    ///
    /// Based on Java's getVehicleSpeed().
    pub fn vehicle_speed(&self) -> f32 {
        let base_speed = 1.0; // moveSpeed from attributes
        let cold_multiplier = if self.is_cold() { 0.35 } else { 0.55 };
        base_speed * cold_multiplier * self.boost_multiplier()
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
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

/// Turtle entity
///
/// Turtles are semi-aquatic creatures that lay eggs on beaches.
pub struct TurtleEntity {
    /// The animal entity this turtle wraps
    animal: AnimalEntity,
}

impl TurtleEntity {
    /// Adult size multiplier (Java uses 0.7)
    const ADULT_SIZE_MULTIPLIER: f32 = 0.7;
    /// Baby size (0.3 Java scale * 0.5 Bedrock difference)
    const BABY_SIZE: f32 = 0.3 * 0.5;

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
    ///
    /// Based on Java's setPregnant(BooleanEntityMetadata).
    pub fn set_pregnant(&self, pregnant: bool) {
        self.animal.mob().base().set_flag(EntityFlag::IsPregnant, pregnant);
    }

    /// Check if pregnant
    pub fn is_pregnant(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::IsPregnant)
    }

    /// Set laying egg state
    ///
    /// Based on Java's setLayingEgg(BooleanEntityMetadata).
    pub fn set_laying_egg(&self, laying_egg: bool) {
        self.animal.mob().base().set_flag(EntityFlag::LayingEgg, laying_egg);
    }

    /// Check if laying egg
    pub fn is_laying_egg(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::LayingEgg)
    }

    /// Get adult size multiplier
    pub fn adult_size(&self) -> f32 {
        Self::ADULT_SIZE_MULTIPLIER
    }

    /// Get baby size
    pub fn baby_size(&self) -> f32 {
        Self::BABY_SIZE
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for TurtleEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false // Turtles cannot be leashed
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

/// Sniffer state (mapped from Java SnifferState)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SnifferState {
    #[default]
    Idling,
    FeelingHappy,
    Scenting,
    Sniffing,
    Searching,
    Digging,
    Rising,
}

impl SnifferState {
    /// Convert from Java ordinal
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Idling,
            1 => Self::FeelingHappy,
            2 => Self::Scenting,
            3 => Self::Sniffing,
            4 => Self::Searching,
            5 => Self::Digging,
            6 => Self::Rising,
            _ => Self::Idling,
        }
    }
}

/// Sniffer entity
///
/// Sniffers are ancient creatures that dig for seeds.
pub struct SnifferEntity {
    /// The animal entity this sniffer wraps
    animal: AnimalEntity,
    /// Current sniffer state
    state: parking_lot::RwLock<SnifferState>,
    /// Dig ticks remaining
    dig_ticks: AtomicI32,
}

impl SnifferEntity {
    /// Digging height offset
    const DIGGING_HEIGHT_OFFSET: f32 = 0.4;
    /// Dig animation end tick
    const DIG_END: i32 = 120;
    /// Dig animation start tick (DIG_END - 34)
    const DIG_START: i32 = 86;

    /// Create a new sniffer entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:sniffer", AnimalFoodType::SnifferFood),
            state: parking_lot::RwLock::new(SnifferState::default()),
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
            state: parking_lot::RwLock::new(SnifferState::default()),
            dig_ticks: AtomicI32::new(0),
        }
    }

    /// Set sniffer state
    ///
    /// Based on Java's setSnifferState(ObjectEntityMetadata<SnifferState>).
    pub fn set_sniffer_state(&self, state: SnifferState) {
        *self.state.write() = state;

        // Map Java sniffer states to Bedrock entity flags
        self.animal.mob().base().set_flag(EntityFlag::FeelingHappy, state == SnifferState::FeelingHappy);
        self.animal.mob().base().set_flag(EntityFlag::Scenting, state == SnifferState::Sniffing); // Sniffing -> Scenting
        self.animal.mob().base().set_flag(EntityFlag::Searching, state == SnifferState::Searching);
        self.animal.mob().base().set_flag(EntityFlag::Digging, state == SnifferState::Digging);
        self.animal.mob().base().set_flag(EntityFlag::Rising, state == SnifferState::Rising);

        if state == SnifferState::Digging {
            self.dig_ticks.store(Self::DIG_END, Ordering::Relaxed);
        } else {
            self.dig_ticks.store(0, Ordering::Relaxed);
        }
    }

    /// Get current sniffer state
    pub fn state(&self) -> SnifferState {
        *self.state.read()
    }

    /// Get remaining dig ticks
    pub fn dig_ticks(&self) -> i32 {
        self.dig_ticks.load(Ordering::Relaxed)
    }

    /// Check if currently digging (should spawn particles)
    pub fn is_digging_particles(&self) -> bool {
        let ticks = self.dig_ticks.load(Ordering::Relaxed);
        ticks > 0 && ticks < Self::DIG_START
    }

    /// Get digging height for bounding box
    pub fn digging_height(&self, base_height: f32) -> f32 {
        base_height - Self::DIGGING_HEIGHT_OFFSET
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Tickable for SnifferEntity {
    fn tick(&self, _session: &crate::session::GeyserSession) {
        let ticks = self.dig_ticks.load(Ordering::Relaxed);
        if ticks > 0 {
            self.dig_ticks.store(ticks - 1, Ordering::Relaxed);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frog_creation() {
        let frog = FrogEntity::new(123);
        assert_eq!(frog.geyser_id(), 123);
        assert_eq!(frog.bedrock_entity_type(), "minecraft:frog");
    }

    #[test]
    fn test_frog_pose() {
        let frog = FrogEntity::new(1);

        frog.set_pose(FrogPose::LongJumping);
        assert!(frog.base().get_flag(EntityFlag::JumpGoalJump));

        frog.set_pose(FrogPose::Croaking);
        assert!(frog.base().get_flag(EntityFlag::Croaking));

        frog.set_pose(FrogPose::UsingTongue);
        assert!(frog.base().get_flag(EntityFlag::EatMob));
    }

    #[test]
    fn test_frog_variant() {
        let frog = FrogEntity::new(1);
        frog.set_bedrock_variant_id(2);
        assert_eq!(frog.variant(), FrogVariant::Warm);
    }

    #[test]
    fn test_frog_tongue_target() {
        let frog = FrogEntity::new(1);
        frog.set_tongue_target(Some(42));
        assert_eq!(frog.tongue_target_id(), 42);

        frog.set_tongue_target(None);
        assert_eq!(frog.tongue_target_id(), 0);
    }

    #[test]
    fn test_axolotl_creation() {
        let axolotl = AxolotlEntity::new(123);
        assert_eq!(axolotl.geyser_id(), 123);
        assert_eq!(axolotl.bedrock_entity_type(), "minecraft:axolotl");
        assert_eq!(axolotl.max_air(), 6000);
    }

    #[test]
    fn test_axolotl_variant_remapping() {
        let axolotl = AxolotlEntity::new(1);

        // Java variant 1 (Wild/brown) should map to Bedrock 3
        axolotl.set_variant(1);
        assert_eq!(axolotl.variant(), AxolotlVariant::Wild);

        // Java variant 3 (Cyan) should map to Bedrock 1
        axolotl.set_variant(3);
        assert_eq!(axolotl.variant(), AxolotlVariant::Cyan);
    }

    #[test]
    fn test_axolotl_playing_dead() {
        let axolotl = AxolotlEntity::new(1);
        assert!(!axolotl.is_playing_dead());

        axolotl.set_playing_dead(true);
        assert!(axolotl.is_playing_dead());
        assert!(axolotl.base().get_flag(EntityFlag::PlayingDead));
    }

    #[test]
    fn test_axolotl_can_be_leashed() {
        let axolotl = AxolotlEntity::new(1);
        assert!(axolotl.can_be_leashed());
    }

    #[test]
    fn test_strider_creation() {
        let strider = StriderEntity::new(123);
        assert_eq!(strider.geyser_id(), 123);
        assert_eq!(strider.bedrock_entity_type(), "minecraft:strider");

        // Should start with fire immunity and breathing
        assert!(strider.base().get_flag(EntityFlag::FireImmune));
        assert!(strider.base().get_flag(EntityFlag::Breathing));
    }

    #[test]
    fn test_strider_cold_state() {
        let strider = StriderEntity::new(1);
        assert!(!strider.is_cold());

        strider.set_cold(true);
        assert!(strider.is_cold());

        strider.update_bedrock_metadata(None);
        assert!(strider.base().get_flag(EntityFlag::Shaking));
        assert!(!strider.base().get_flag(EntityFlag::Breathing));
    }

    #[test]
    fn test_strider_boost() {
        let strider = StriderEntity::new(1);
        strider.set_boost(100);
        assert_eq!(strider.boost_time(), 100);

        strider.tick_boost();
        assert_eq!(strider.boost_time(), 99);

        // Boost multiplier should be > 1 when boosting
        assert!(strider.boost_multiplier() > 1.0);
    }

    #[test]
    fn test_strider_vehicle_speed() {
        let strider = StriderEntity::new(1);

        // Warm strider (not cold)
        strider.set_cold(false);
        let warm_speed = strider.vehicle_speed();

        // Cold strider
        strider.set_cold(true);
        let cold_speed = strider.vehicle_speed();

        // Cold strider should be slower
        assert!(cold_speed < warm_speed);
    }

    #[test]
    fn test_strider_saddled() {
        let strider = StriderEntity::new(1);
        assert!(!strider.is_saddled());

        strider.set_saddled(true);
        assert!(strider.is_saddled());
    }

    #[test]
    fn test_turtle_creation() {
        let turtle = TurtleEntity::new(123);
        assert_eq!(turtle.geyser_id(), 123);
        assert_eq!(turtle.bedrock_entity_type(), "minecraft:turtle");
    }

    #[test]
    fn test_turtle_cannot_be_leashed() {
        let turtle = TurtleEntity::new(1);
        assert!(!turtle.can_be_leashed());
    }

    #[test]
    fn test_turtle_pregnant() {
        let turtle = TurtleEntity::new(1);
        assert!(!turtle.is_pregnant());

        turtle.set_pregnant(true);
        assert!(turtle.is_pregnant());
    }

    #[test]
    fn test_turtle_laying_egg() {
        let turtle = TurtleEntity::new(1);
        assert!(!turtle.is_laying_egg());

        turtle.set_laying_egg(true);
        assert!(turtle.is_laying_egg());
    }

    #[test]
    fn test_turtle_sizes() {
        let turtle = TurtleEntity::new(1);
        assert_eq!(turtle.adult_size(), 0.7);
        assert_eq!(turtle.baby_size(), 0.15); // 0.3 * 0.5
    }

    #[test]
    fn test_sniffer_creation() {
        let sniffer = SnifferEntity::new(123);
        assert_eq!(sniffer.geyser_id(), 123);
        assert_eq!(sniffer.bedrock_entity_type(), "minecraft:sniffer");
    }

    #[test]
    fn test_sniffer_states() {
        let sniffer = SnifferEntity::new(1);

        sniffer.set_sniffer_state(SnifferState::FeelingHappy);
        assert_eq!(sniffer.state(), SnifferState::FeelingHappy);
        assert!(sniffer.base().get_flag(EntityFlag::FeelingHappy));

        sniffer.set_sniffer_state(SnifferState::Sniffing);
        assert!(sniffer.base().get_flag(EntityFlag::Scenting));

        sniffer.set_sniffer_state(SnifferState::Searching);
        assert!(sniffer.base().get_flag(EntityFlag::Searching));

        sniffer.set_sniffer_state(SnifferState::Digging);
        assert!(sniffer.base().get_flag(EntityFlag::Digging));
        assert_eq!(sniffer.dig_ticks(), 120); // DIG_END

        sniffer.set_sniffer_state(SnifferState::Rising);
        assert!(sniffer.base().get_flag(EntityFlag::Rising));
    }

    #[test]
    fn test_sniffer_dig_ticks() {
        let sniffer = SnifferEntity::new(1);

        sniffer.set_sniffer_state(SnifferState::Digging);
        assert_eq!(sniffer.dig_ticks(), 120);

        // Manually tick the dig counter
        let ticks = sniffer.dig_ticks.load(Ordering::Relaxed);
        sniffer.dig_ticks.store(ticks - 1, Ordering::Relaxed);
        assert_eq!(sniffer.dig_ticks(), 119);

        // Reset when state changes
        sniffer.set_sniffer_state(SnifferState::Idling);
        assert_eq!(sniffer.dig_ticks(), 0);
    }

    #[test]
    fn test_sniffer_digging_height() {
        let sniffer = SnifferEntity::new(1);
        let base_height = 1.75;
        let digging_height = sniffer.digging_height(base_height);
        assert!((digging_height - 1.35).abs() < 0.01); // 1.75 - 0.4
    }

    #[test]
    fn test_frog_variant_from_ordinal() {
        assert_eq!(FrogVariant::from_ordinal(0), FrogVariant::Temperate);
        assert_eq!(FrogVariant::from_ordinal(1), FrogVariant::Cold);
        assert_eq!(FrogVariant::from_ordinal(2), FrogVariant::Warm);
        assert_eq!(FrogVariant::from_ordinal(99), FrogVariant::Temperate); // Default
    }

    #[test]
    fn test_sniffer_state_from_ordinal() {
        assert_eq!(SnifferState::from_ordinal(0), SnifferState::Idling);
        assert_eq!(SnifferState::from_ordinal(1), SnifferState::FeelingHappy);
        assert_eq!(SnifferState::from_ordinal(5), SnifferState::Digging);
        assert_eq!(SnifferState::from_ordinal(6), SnifferState::Rising);
        assert_eq!(SnifferState::from_ordinal(99), SnifferState::Idling); // Default
    }
}
