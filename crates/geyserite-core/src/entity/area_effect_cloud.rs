//! Area effect cloud entity
//!
//! Ported from: org/geysermc/geyser/entity/type/AreaEffectCloudEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/AreaEffectCloudEntity.java
//!
//! Represents a lingering potion effect cloud that applies status effects
//! to entities within its radius.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};

/// Entity data type IDs for area effect cloud
mod entity_data {
    /// AREA_EFFECT_CLOUD_RADIUS (float) - radius of the cloud
    pub const AREA_EFFECT_CLOUD_RADIUS: u32 = 60;
    /// AREA_EFFECT_CLOUD_WAITING (int) - unused in Geyser
    pub const _AREA_EFFECT_CLOUD_WAITING: u32 = 61;
    /// AREA_EFFECT_CLOUD_PARTICLE (int) - particle type ID
    pub const AREA_EFFECT_CLOUD_PARTICLE: u32 = 62;
    /// AREA_EFFECT_CLOUD_DURATION (int) - duration in ticks
    pub const AREA_EFFECT_CLOUD_DURATION: u32 = 94;
    /// AREA_EFFECT_CLOUD_SPAWN_TIME (int) - spawn time
    pub const _AREA_EFFECT_CLOUD_SPAWN_TIME: u32 = 95;
    /// AREA_EFFECT_CLOUD_CHANGE_RATE (float) - rate of radius change
    pub const AREA_EFFECT_CLOUD_CHANGE_RATE: u32 = 96;
    /// AREA_EFFECT_CLOUD_CHANGE_ON_PICKUP (float) - radius change on pickup
    pub const AREA_EFFECT_CLOUD_CHANGE_ON_PICKUP: u32 = 97;
    /// EFFECT_COLOR (int) - color of the effect
    pub const EFFECT_COLOR: u32 = 41;
    /// WIDTH (float) - entity bounding box width
    pub const WIDTH: u32 = 53;
}

/// Area effect cloud entity
///
/// A cloud of lingering potion particles that applies effects to entities
/// that enter its area. Radius shrinks over time on Java Edition.
pub struct AreaEffectCloudEntity {
    /// Base entity data
    base: EntityBase,

    /// Cloud radius (0.5 to 32.0)
    radius: f32,

    /// Particle type ID (Bedrock particle type)
    particle: i32,

    /// Effect color (ARGB format)
    effect_color: i32,
}

impl AreaEffectCloudEntity {
    /// Create a new area effect cloud entity
    pub fn new(geyser_id: u64) -> Self {
        let base = EntityBase::new(geyser_id);

        // Set FIRE_IMMUNE flag as per Java Geyser
        base.set_flag(EntityFlag::FireImmune, true);

        Self {
            base,
            radius: 3.0, // Default radius
            particle: 0,
            effect_color: 0,
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.base.set_position(position);
        entity
    }

    /// Initialize default metadata values
    ///
    /// Called when first spawning the entity. Sets up the required
    /// entity data for the cloud to display correctly on Bedrock.
    pub fn initialize_metadata(&self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Without this the cloud doesn't appear
        self.base
            .set_entity_data(entity_data::AREA_EFFECT_CLOUD_DURATION, EntityDataValue::Int(i32::MAX));

        // This disabled client side shrink of the cloud
        self.base
            .set_entity_data(entity_data::AREA_EFFECT_CLOUD_RADIUS, EntityDataValue::Float(3.0));
        self.base.set_entity_data(
            entity_data::AREA_EFFECT_CLOUD_CHANGE_ON_PICKUP,
            EntityDataValue::Float(f32::MIN),
        );

        // Still needed for these to show up (deprecated in newer versions but still functional)
        self.base.set_entity_data(
            entity_data::AREA_EFFECT_CLOUD_CHANGE_RATE,
            EntityDataValue::Float(f32::MIN),
        );
    }

    /// Set the cloud radius from Java metadata
    ///
    /// Based on Java's setRadius(FloatEntityMetadata) method.
    /// Clamps the value to 0.5-32.0 range. Values less than 0.5 cause despawn.
    pub fn set_radius(&mut self, radius: f32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Anything less than 0.5 will cause the cloud to despawn
        let clamped = radius.clamp(0.5, 32.0);
        self.radius = clamped;

        self.base
            .set_entity_data(entity_data::AREA_EFFECT_CLOUD_RADIUS, EntityDataValue::Float(clamped));
        self.base
            .set_entity_data(entity_data::WIDTH, EntityDataValue::Float(2.0 * clamped));
    }

    /// Get the current radius
    pub fn radius(&self) -> f32 {
        self.radius
    }

    /// Set the particle type (Bedrock particle type ID)
    ///
    /// Based on Java's setParticle() method.
    /// The particle type should be translated from Java particle to Bedrock.
    pub fn set_particle(&mut self, particle: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.particle = particle;
        self.base.set_entity_data(
            entity_data::AREA_EFFECT_CLOUD_PARTICLE,
            EntityDataValue::Int(particle),
        );
    }

    /// Get the current particle type
    pub fn particle(&self) -> i32 {
        self.particle
    }

    /// Set the effect color (for ColorParticleData)
    ///
    /// Based on Java's setParticle() when particle data is ColorParticleData.
    /// Color is in ARGB format.
    pub fn set_effect_color(&mut self, color: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.effect_color = color;
        self.base
            .set_entity_data(entity_data::EFFECT_COLOR, EntityDataValue::Int(color));
    }

    /// Get the current effect color
    pub fn effect_color(&self) -> i32 {
        self.effect_color
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Entity for AreaEffectCloudEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:area_effect_cloud"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_area_effect_cloud_creation() {
        let cloud = AreaEffectCloudEntity::new(123);
        assert_eq!(cloud.geyser_id(), 123);
        assert_eq!(cloud.bedrock_entity_type(), "minecraft:area_effect_cloud");
        assert_eq!(cloud.radius(), 3.0);

        // Should have FIRE_IMMUNE flag set
        assert!(cloud.base.get_flag(EntityFlag::FireImmune));
    }

    #[test]
    fn test_area_effect_cloud_with_position() {
        let pos = Vec3f::new(10.0, 64.0, -20.5);
        let cloud = AreaEffectCloudEntity::with_position(456, pos);
        assert_eq!(cloud.position().x, 10.0);
        assert_eq!(cloud.position().y, 64.0);
        assert_eq!(cloud.position().z, -20.5);
    }

    #[test]
    fn test_radius_clamping() {
        let mut cloud = AreaEffectCloudEntity::new(1);

        // Test min clamping
        cloud.set_radius(0.1);
        assert_eq!(cloud.radius(), 0.5);

        // Test max clamping
        cloud.set_radius(100.0);
        assert_eq!(cloud.radius(), 32.0);

        // Test valid value
        cloud.set_radius(5.0);
        assert_eq!(cloud.radius(), 5.0);
    }

    #[test]
    fn test_initialize_metadata() {
        let cloud = AreaEffectCloudEntity::new(1);
        cloud.initialize_metadata();

        let data = cloud.build_entity_data();

        // Check that DURATION is set to MAX
        use bedrock_protocol_rs::types::EntityDataValue;
        assert!(matches!(
            data.entries.get(&entity_data::AREA_EFFECT_CLOUD_DURATION),
            Some(EntityDataValue::Int(i32::MAX))
        ));

        // Check that RADIUS is set to 3.0
        assert!(matches!(
            data.entries.get(&entity_data::AREA_EFFECT_CLOUD_RADIUS),
            Some(EntityDataValue::Float(r)) if (*r - 3.0).abs() < f32::EPSILON
        ));
    }

    #[test]
    fn test_particle_and_color() {
        let mut cloud = AreaEffectCloudEntity::new(1);

        cloud.set_particle(42);
        assert_eq!(cloud.particle(), 42);

        cloud.set_effect_color(0x0000FF00u32 as i32); // Green
        assert_eq!(cloud.effect_color(), 0x0000FF00u32 as i32);
    }
}
