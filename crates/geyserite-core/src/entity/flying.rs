//! Flying entity - mobs that fly through the air
//!
//! Ported from: org/geysermc/geyser/entity/type/living/FlyingEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/FlyingEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/GhastEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/GhastEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/PhantomEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/PhantomEntity.java
//!
//! Flying entities are mobs that move through the air like ghasts and phantoms.

use super::base::{Entity, EntityBase, Vec3f};
use super::mob::{Leashable, MobEntity};

/// Entity data type ID for charge amount (used by ghast)
const ENTITY_DATA_CHARGE_AMOUNT: u32 = 79; // EntityDataTypes.CHARGE_AMOUNT

/// Entity data type ID for scale
const ENTITY_DATA_SCALE: u32 = 38; // EntityDataTypes.SCALE

/// Entity data type ID for bounding box width
const ENTITY_DATA_BOUNDING_BOX_WIDTH: u32 = 54; // EntityDataTypes.BOUNDING_BOX_WIDTH

/// Entity data type ID for bounding box height
const ENTITY_DATA_BOUNDING_BOX_HEIGHT: u32 = 55; // EntityDataTypes.BOUNDING_BOX_HEIGHT

/// Flying entity base class
///
/// Flying entities are mobs that naturally fly through the air.
pub struct FlyingEntity {
    /// The mob entity this flying entity wraps
    mob: MobEntity,
}

impl FlyingEntity {
    /// Create a new flying entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            mob: MobEntity::new(geyser_id, entity_type),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            mob: MobEntity::with_position(geyser_id, entity_type, position),
        }
    }

    /// Get the mob entity base
    pub fn mob(&self) -> &MobEntity {
        &self.mob
    }

    /// Get mutable mob entity base
    pub fn mob_mut(&mut self) -> &mut MobEntity {
        &mut self.mob
    }
}

impl Leashable for FlyingEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }
}

impl Entity for FlyingEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.mob.bedrock_entity_type()
    }
}

/// Ghast entity
///
/// Ghasts are large flying mobs that shoot fireballs.
/// They have an attacking state that changes their face expression.
pub struct GhastEntity {
    /// Base flying entity
    flying: FlyingEntity,
}

impl GhastEntity {
    /// Create a new ghast entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            flying: FlyingEntity::new(geyser_id, "minecraft:ghast"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            flying: FlyingEntity::with_position(geyser_id, "minecraft:ghast", position),
        }
    }

    /// Set whether the ghast is attacking
    ///
    /// When attacking, the ghast shows a different face expression on Bedrock.
    pub fn set_attacking(&self, attacking: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let charge_amount: i8 = if attacking { 1 } else { 0 };
        self.flying
            .mob
            .base()
            .set_entity_data(ENTITY_DATA_CHARGE_AMOUNT, EntityDataValue::Byte(charge_amount));
    }

    /// Check if this is an enemy (always true for ghast)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.flying.mob.base().build_entity_data()
    }
}

impl Leashable for GhastEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.flying.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.flying.leash_holder_bedrock_id()
    }
}

impl Entity for GhastEntity {
    fn base(&self) -> &EntityBase {
        self.flying.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:ghast"
    }
}

/// Phantom entity
///
/// Phantoms are flying undead mobs that spawn when players haven't slept.
/// Their size scales based on the server-sent size value.
pub struct PhantomEntity {
    /// Base flying entity
    flying: FlyingEntity,

    /// Default width for scale calculations
    default_width: f32,

    /// Default height for scale calculations
    default_height: f32,
}

impl PhantomEntity {
    /// Default phantom width
    const DEFAULT_WIDTH: f32 = 0.9;

    /// Default phantom height
    const DEFAULT_HEIGHT: f32 = 0.5;

    /// Create a new phantom entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            flying: FlyingEntity::new(geyser_id, "minecraft:phantom"),
            default_width: Self::DEFAULT_WIDTH,
            default_height: Self::DEFAULT_HEIGHT,
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            flying: FlyingEntity::with_position(geyser_id, "minecraft:phantom", position),
            default_width: Self::DEFAULT_WIDTH,
            default_height: Self::DEFAULT_HEIGHT,
        }
    }

    /// Set phantom scale from Java metadata
    ///
    /// Based on Java's setPhantomScale(IntEntityMetadata).
    /// Phantoms grow larger based on the size value.
    pub fn set_phantom_scale(&self, size: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let model_scale = 1.0 + 0.15 * size as f32;
        let bounds_scale = (1.0 + (0.2 * size as f32) / self.default_width) / model_scale;

        let new_width = bounds_scale * self.default_width;
        let new_height = bounds_scale * self.default_height;

        // Set bounding box dimensions
        self.flying.mob.base().set_entity_data(
            ENTITY_DATA_BOUNDING_BOX_WIDTH,
            EntityDataValue::Float(new_width),
        );
        self.flying.mob.base().set_entity_data(
            ENTITY_DATA_BOUNDING_BOX_HEIGHT,
            EntityDataValue::Float(new_height),
        );

        // Set scale
        self.flying
            .mob
            .base()
            .set_entity_data(ENTITY_DATA_SCALE, EntityDataValue::Float(model_scale));
    }

    /// Check if this is an enemy (always true for phantom)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.flying.mob.base().build_entity_data()
    }
}

impl Leashable for PhantomEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.flying.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.flying.leash_holder_bedrock_id()
    }
}

impl Entity for PhantomEntity {
    fn base(&self) -> &EntityBase {
        self.flying.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:phantom"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flying_creation() {
        let flying = FlyingEntity::new(123, "minecraft:ghast");
        assert_eq!(flying.geyser_id(), 123);
    }

    #[test]
    fn test_ghast_creation() {
        let ghast = GhastEntity::new(456);
        assert_eq!(ghast.geyser_id(), 456);
        assert_eq!(ghast.bedrock_entity_type(), "minecraft:ghast");
        assert!(ghast.is_enemy());
    }

    #[test]
    fn test_ghast_with_position() {
        let pos = Vec3f::new(100.0, 80.0, -50.0);
        let ghast = GhastEntity::with_position(789, pos);
        assert_eq!(ghast.position().x, 100.0);
        assert_eq!(ghast.position().y, 80.0);
        assert_eq!(ghast.position().z, -50.0);
    }

    #[test]
    fn test_ghast_attacking() {
        let ghast = GhastEntity::new(1);

        // Set attacking
        ghast.set_attacking(true);
        let data = ghast.build_entity_data();

        use bedrock_protocol_rs::types::EntityDataValue;
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_CHARGE_AMOUNT),
            Some(EntityDataValue::Byte(1))
        ));

        // Set not attacking
        ghast.set_attacking(false);
        let data = ghast.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_CHARGE_AMOUNT),
            Some(EntityDataValue::Byte(0))
        ));
    }

    #[test]
    fn test_phantom_creation() {
        let phantom = PhantomEntity::new(456);
        assert_eq!(phantom.geyser_id(), 456);
        assert_eq!(phantom.bedrock_entity_type(), "minecraft:phantom");
        assert!(phantom.is_enemy());
    }

    #[test]
    fn test_phantom_with_position() {
        let pos = Vec3f::new(100.0, 80.0, -50.0);
        let phantom = PhantomEntity::with_position(789, pos);
        assert_eq!(phantom.position().x, 100.0);
        assert_eq!(phantom.position().y, 80.0);
        assert_eq!(phantom.position().z, -50.0);
    }

    #[test]
    fn test_phantom_scale() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let phantom = PhantomEntity::new(1);

        // Set size to 2 (model_scale = 1 + 0.15 * 2 = 1.3)
        phantom.set_phantom_scale(2);
        let data = phantom.build_entity_data();

        if let Some(EntityDataValue::Float(scale)) = data.entries.get(&ENTITY_DATA_SCALE) {
            assert!((scale - 1.3).abs() < 0.001, "Expected scale ~1.3, got {}", scale);
        } else {
            panic!("Expected scale to be set");
        }
    }
}
