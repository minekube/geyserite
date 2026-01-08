//! Remaining animal entities - Ocelot, PolarBear, Hoglin, Armadillo
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/animal/OcelotEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/PolarBearEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/HoglinEntity.java
//! - org/geysermc/geyser/entity/type/living/animal/ArmadilloEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal

use std::sync::atomic::{AtomicBool, Ordering};

use super::animal::{AnimalEntity, AnimalFoodType};
use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;

/// Entity data type ID for target entity
const ENTITY_DATA_TARGET_EID: u32 = 5; // EntityDataTypes.TARGET_EID

/// Ocelot entity
///
/// Ocelots are wild cats that can be tamed by feeding them fish.
pub struct OcelotEntity {
    /// The animal entity this ocelot wraps
    animal: AnimalEntity,
}

impl OcelotEntity {
    /// Feed distance squared (3 blocks = 9)
    const FEED_DISTANCE_SQUARED: f32 = 9.0;

    /// Create a new ocelot entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:ocelot", AnimalFoodType::CatFood),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:ocelot",
                position,
                AnimalFoodType::CatFood,
            ),
        }
    }

    /// Set trusting state
    pub fn set_trusting(&self, trusting: bool) {
        self.animal.mob().base().set_flag(EntityFlag::Trusting, trusting);
    }

    /// Check if trusting
    pub fn is_trusting(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Trusting)
    }

    /// Check if the player is close enough to feed this ocelot
    pub fn can_feed_at_distance(&self, player_position: Vec3f) -> bool {
        let pos = self.animal.mob().base().position();
        let dx = pos.x - player_position.x;
        let dy = pos.y - player_position.y;
        let dz = pos.z - player_position.z;
        let dist_sq = dx * dx + dy * dy + dz * dz;
        dist_sq < Self::FEED_DISTANCE_SQUARED
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for OcelotEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for OcelotEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:ocelot"
    }
}

/// Polar bear entity
///
/// Polar bears are neutral mobs that can't be fed or bred.
pub struct PolarBearEntity {
    /// The animal entity this polar bear wraps
    animal: AnimalEntity,
}

impl PolarBearEntity {
    /// Create a new polar bear entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            // Polar bears have no food (can't be fed)
            animal: AnimalEntity::new(geyser_id, "minecraft:polar_bear", AnimalFoodType::None),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:polar_bear",
                position,
                AnimalFoodType::None,
            ),
        }
    }

    /// Set standing (on hind legs) state
    pub fn set_standing_up(&self, standing: bool) {
        self.animal.mob().base().set_flag(EntityFlag::Standing, standing);
    }

    /// Check if standing
    pub fn is_standing_up(&self) -> bool {
        self.animal.mob().base().get_flag(EntityFlag::Standing)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for PolarBearEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for PolarBearEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:polar_bear"
    }
}

/// Hoglin entity
///
/// Hoglins are hostile nether animals that can be bred with crimson fungi.
/// They shake when outside the nether and not immune to zombification.
pub struct HoglinEntity {
    /// The animal entity this hoglin wraps
    animal: AnimalEntity,
    /// Whether this hoglin is immune to zombification
    is_immune_to_zombification: AtomicBool,
    /// Whether the current dimension is piglin-safe (nether)
    is_in_piglin_safe_dimension: AtomicBool,
}

impl HoglinEntity {
    /// Create a new hoglin entity
    pub fn new(geyser_id: u64) -> Self {
        let entity = Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:hoglin", AnimalFoodType::NetherFungi),
            is_immune_to_zombification: AtomicBool::new(false),
            is_in_piglin_safe_dimension: AtomicBool::new(true), // Assume nether by default
        };
        // Hoglins start with shaking flag based on dimension
        entity.update_shaking_state();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:hoglin",
                position,
                AnimalFoodType::NetherFungi,
            ),
            is_immune_to_zombification: AtomicBool::new(false),
            is_in_piglin_safe_dimension: AtomicBool::new(true),
        };
        entity.update_shaking_state();
        entity
    }

    /// Set immune to zombification from Java metadata
    ///
    /// Based on Java's setImmuneToZombification(BooleanEntityMetadata).
    pub fn set_immune_to_zombification(&self, immune: bool) {
        self.is_immune_to_zombification.store(immune, Ordering::Relaxed);
        self.update_shaking_state();
    }

    /// Check if immune to zombification
    pub fn is_immune_to_zombification(&self) -> bool {
        self.is_immune_to_zombification.load(Ordering::Relaxed)
    }

    /// Set whether in piglin-safe dimension (nether)
    pub fn set_in_piglin_safe_dimension(&self, safe: bool) {
        self.is_in_piglin_safe_dimension.store(safe, Ordering::Relaxed);
        self.update_shaking_state();
    }

    /// Update shaking state based on zombification immunity and dimension
    fn update_shaking_state(&self) {
        let is_immune = self.is_immune_to_zombification.load(Ordering::Relaxed);
        let is_safe = self.is_in_piglin_safe_dimension.load(Ordering::Relaxed);
        // Shaking when not immune and not in piglin-safe dimension
        let should_shake = !is_immune && !is_safe;
        self.animal.mob().base().set_flag(EntityFlag::Shaking, should_shake);
    }

    /// Set target entity for this hoglin
    ///
    /// Hoglins track their target entity for attack behavior.
    pub fn set_target_entity(&self, bedrock_entity_id: i64) {
        use bedrock_protocol_rs::types::EntityDataValue;
        self.animal.mob().base().set_entity_data(
            ENTITY_DATA_TARGET_EID,
            EntityDataValue::Long(bedrock_entity_id),
        );
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for HoglinEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        true // Hoglins can be leashed
    }
}

impl Entity for HoglinEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:hoglin"
    }
}

/// Armadillo state (Bedrock property values)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArmadilloState {
    #[default]
    Unrolled = 0,
    RolledUp = 1,
    RolledUpPeeking = 2,
    RolledUpRelaxing = 3,
    RolledUpUnrolling = 4,
}

impl ArmadilloState {
    /// Convert from Java ArmadilloState ordinal
    pub fn from_java_state(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Unrolled,      // IDLE
            1 => Self::RolledUp,      // ROLLING
            2 => Self::RolledUpRelaxing, // SCARED
            3 => Self::RolledUpUnrolling, // UNROLLING
            _ => Self::Unrolled,
        }
    }
}

/// Armadillo entity
///
/// Armadillos are passive mobs that can roll up when scared.
pub struct ArmadilloEntity {
    /// The animal entity this armadillo wraps
    animal: AnimalEntity,
    /// Current armadillo state
    state: parking_lot::RwLock<ArmadilloState>,
}

impl ArmadilloEntity {
    /// Create a new armadillo entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            animal: AnimalEntity::new(geyser_id, "minecraft:armadillo", AnimalFoodType::ArmadilloFood),
            state: parking_lot::RwLock::new(ArmadilloState::default()),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            animal: AnimalEntity::with_position(
                geyser_id,
                "minecraft:armadillo",
                position,
                AnimalFoodType::ArmadilloFood,
            ),
            state: parking_lot::RwLock::new(ArmadilloState::default()),
        }
    }

    /// Set armadillo state from Java metadata
    ///
    /// Based on Java's setArmadilloState(ObjectEntityMetadata<ArmadilloState>).
    pub fn set_armadillo_state(&self, java_state: i32) {
        let state = match java_state {
            0 => ArmadilloState::Unrolled,           // IDLE
            1 => ArmadilloState::RolledUp,           // ROLLING
            2 => ArmadilloState::RolledUpRelaxing,   // SCARED
            3 => ArmadilloState::RolledUpUnrolling,  // UNROLLING
            _ => ArmadilloState::Unrolled,
        };
        *self.state.write() = state;
    }

    /// Get current armadillo state
    pub fn state(&self) -> ArmadilloState {
        *self.state.read()
    }

    /// Handle peeking event
    ///
    /// Based on Java's onPeeking().
    /// Should be called when receiving the peeking event.
    pub fn on_peeking(&self) {
        let current_state = *self.state.read();
        if current_state == ArmadilloState::RolledUpRelaxing {
            // Transition to peeking state
            *self.state.write() = ArmadilloState::RolledUpPeeking;
        }
    }

    /// Reset from peeking to relaxing state
    ///
    /// Called after peeking animation completes.
    pub fn reset_from_peeking(&self) {
        let current_state = *self.state.read();
        if current_state == ArmadilloState::RolledUpPeeking {
            *self.state.write() = ArmadilloState::RolledUpRelaxing;
        }
    }

    /// Check if rolled up (any rolled state)
    pub fn is_rolled_up(&self) -> bool {
        let state = *self.state.read();
        !matches!(state, ArmadilloState::Unrolled)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.animal.mob().base().build_entity_data()
    }
}

impl Leashable for ArmadilloEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.animal.mob().set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.animal.mob().leash_holder_bedrock_id()
    }
}

impl Entity for ArmadilloEntity {
    fn base(&self) -> &EntityBase {
        self.animal.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:armadillo"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ocelot_creation() {
        let ocelot = OcelotEntity::new(123);
        assert_eq!(ocelot.geyser_id(), 123);
        assert_eq!(ocelot.bedrock_entity_type(), "minecraft:ocelot");
    }

    #[test]
    fn test_ocelot_trusting() {
        let ocelot = OcelotEntity::new(1);
        assert!(!ocelot.is_trusting());

        ocelot.set_trusting(true);
        assert!(ocelot.is_trusting());
        assert!(ocelot.base().get_flag(EntityFlag::Trusting));
    }

    #[test]
    fn test_ocelot_feed_distance() {
        let ocelot = OcelotEntity::with_position(1, Vec3f::new(0.0, 0.0, 0.0));

        // Player at 2 blocks away - should be able to feed
        assert!(ocelot.can_feed_at_distance(Vec3f::new(2.0, 0.0, 0.0)));

        // Player at 4 blocks away - too far
        assert!(!ocelot.can_feed_at_distance(Vec3f::new(4.0, 0.0, 0.0)));
    }

    #[test]
    fn test_polar_bear_creation() {
        let bear = PolarBearEntity::new(123);
        assert_eq!(bear.geyser_id(), 123);
        assert_eq!(bear.bedrock_entity_type(), "minecraft:polar_bear");
    }

    #[test]
    fn test_polar_bear_standing() {
        let bear = PolarBearEntity::new(1);
        assert!(!bear.is_standing_up());

        bear.set_standing_up(true);
        assert!(bear.is_standing_up());
        assert!(bear.base().get_flag(EntityFlag::Standing));
    }

    #[test]
    fn test_hoglin_creation() {
        let hoglin = HoglinEntity::new(123);
        assert_eq!(hoglin.geyser_id(), 123);
        assert_eq!(hoglin.bedrock_entity_type(), "minecraft:hoglin");
    }

    #[test]
    fn test_hoglin_can_be_leashed() {
        let hoglin = HoglinEntity::new(1);
        assert!(hoglin.can_be_leashed());
    }

    #[test]
    fn test_hoglin_zombification_immunity() {
        let hoglin = HoglinEntity::new(1);

        // Default: not immune, in safe dimension (nether)
        assert!(!hoglin.is_immune_to_zombification());

        // Set immune
        hoglin.set_immune_to_zombification(true);
        assert!(hoglin.is_immune_to_zombification());

        // When immune, should not shake even outside nether
        hoglin.set_in_piglin_safe_dimension(false);
        assert!(!hoglin.base().get_flag(EntityFlag::Shaking));
    }

    #[test]
    fn test_hoglin_shaking_outside_nether() {
        let hoglin = HoglinEntity::new(1);

        // In nether (safe) - no shaking
        hoglin.set_in_piglin_safe_dimension(true);
        assert!(!hoglin.base().get_flag(EntityFlag::Shaking));

        // Outside nether and not immune - should shake
        hoglin.set_in_piglin_safe_dimension(false);
        assert!(hoglin.base().get_flag(EntityFlag::Shaking));

        // Become immune - stop shaking
        hoglin.set_immune_to_zombification(true);
        assert!(!hoglin.base().get_flag(EntityFlag::Shaking));
    }

    #[test]
    fn test_armadillo_creation() {
        let armadillo = ArmadilloEntity::new(123);
        assert_eq!(armadillo.geyser_id(), 123);
        assert_eq!(armadillo.bedrock_entity_type(), "minecraft:armadillo");
    }

    #[test]
    fn test_armadillo_default_state() {
        let armadillo = ArmadilloEntity::new(1);
        assert_eq!(armadillo.state(), ArmadilloState::Unrolled);
        assert!(!armadillo.is_rolled_up());
    }

    #[test]
    fn test_armadillo_state_transitions() {
        let armadillo = ArmadilloEntity::new(1);

        // IDLE -> Unrolled
        armadillo.set_armadillo_state(0);
        assert_eq!(armadillo.state(), ArmadilloState::Unrolled);
        assert!(!armadillo.is_rolled_up());

        // ROLLING -> RolledUp
        armadillo.set_armadillo_state(1);
        assert_eq!(armadillo.state(), ArmadilloState::RolledUp);
        assert!(armadillo.is_rolled_up());

        // SCARED -> RolledUpRelaxing
        armadillo.set_armadillo_state(2);
        assert_eq!(armadillo.state(), ArmadilloState::RolledUpRelaxing);
        assert!(armadillo.is_rolled_up());

        // UNROLLING -> RolledUpUnrolling
        armadillo.set_armadillo_state(3);
        assert_eq!(armadillo.state(), ArmadilloState::RolledUpUnrolling);
        assert!(armadillo.is_rolled_up());
    }

    #[test]
    fn test_armadillo_peeking() {
        let armadillo = ArmadilloEntity::new(1);

        // Set to scared/relaxing state first
        armadillo.set_armadillo_state(2); // SCARED -> RolledUpRelaxing
        assert_eq!(armadillo.state(), ArmadilloState::RolledUpRelaxing);

        // Trigger peeking
        armadillo.on_peeking();
        assert_eq!(armadillo.state(), ArmadilloState::RolledUpPeeking);

        // Reset from peeking
        armadillo.reset_from_peeking();
        assert_eq!(armadillo.state(), ArmadilloState::RolledUpRelaxing);
    }

    #[test]
    fn test_armadillo_peeking_only_when_relaxing() {
        let armadillo = ArmadilloEntity::new(1);

        // When unrolled, peeking should do nothing
        armadillo.set_armadillo_state(0); // IDLE -> Unrolled
        armadillo.on_peeking();
        assert_eq!(armadillo.state(), ArmadilloState::Unrolled);

        // When rolled up (not relaxing), peeking should do nothing
        armadillo.set_armadillo_state(1); // ROLLING -> RolledUp
        armadillo.on_peeking();
        assert_eq!(armadillo.state(), ArmadilloState::RolledUp);
    }

    #[test]
    fn test_armadillo_state_from_java() {
        assert_eq!(ArmadilloState::from_java_state(0), ArmadilloState::Unrolled);
        assert_eq!(ArmadilloState::from_java_state(1), ArmadilloState::RolledUp);
        assert_eq!(ArmadilloState::from_java_state(2), ArmadilloState::RolledUpRelaxing);
        assert_eq!(ArmadilloState::from_java_state(3), ArmadilloState::RolledUpUnrolling);
        assert_eq!(ArmadilloState::from_java_state(99), ArmadilloState::Unrolled); // Default
    }
}
