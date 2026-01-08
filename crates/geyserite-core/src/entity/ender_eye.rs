//! Ender eye entity (Eye of Ender)
//!
//! Ported from: org/geysermc/geyser/entity/type/EnderEyeEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/EnderEyeEntity.java
//!
//! Represents the thrown Eye of Ender that guides players to strongholds.

use super::base::{Entity, EntityBase, Vec3f};

/// Entity data type ID for scale
const ENTITY_DATA_SCALE: u32 = 38; // EntityDataTypes.SCALE

/// Ender eye entity
///
/// The Eye of Ender floats and moves toward the nearest stronghold.
/// On Bedrock, it needs a scale adjustment for correct sizing.
pub struct EnderEyeEntity {
    /// Base entity data
    base: EntityBase,
}

impl EnderEyeEntity {
    /// Create a new ender eye entity
    pub fn new(geyser_id: u64) -> Self {
        use bedrock_protocol_rs::types::EntityDataValue;

        let base = EntityBase::new(geyser_id);

        // Correct sizing - scale to 0.5
        base.set_entity_data(ENTITY_DATA_SCALE, EntityDataValue::Float(0.5));

        Self { base }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.base.set_position(position);
        entity
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Entity for EnderEyeEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:eye_of_ender_signal"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ender_eye_creation() {
        let eye = EnderEyeEntity::new(123);
        assert_eq!(eye.geyser_id(), 123);
        assert_eq!(eye.bedrock_entity_type(), "minecraft:eye_of_ender_signal");
    }

    #[test]
    fn test_ender_eye_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let eye = EnderEyeEntity::with_position(456, pos);
        assert_eq!(eye.position().x, 100.0);
        assert_eq!(eye.position().y, 64.0);
        assert_eq!(eye.position().z, -50.0);
    }

    #[test]
    fn test_entity_data_has_scale() {
        let eye = EnderEyeEntity::new(1);
        let data = eye.build_entity_data();

        use bedrock_protocol_rs::types::EntityDataValue;
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_SCALE),
            Some(EntityDataValue::Float(scale)) if (*scale - 0.5).abs() < 0.001
        ));
    }
}
