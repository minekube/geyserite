//! Experience orb entity
//!
//! Ported from: org/geysermc/geyser/entity/type/ExpOrbEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/ExpOrbEntity.java

use super::base::{Entity, EntityBase, Vec3f};

/// Experience orb entity
///
/// Simple entity that stores experience amount and sets the TRADE_EXPERIENCE
/// metadata for proper visual display on Bedrock.
pub struct ExpOrbEntity {
    /// Base entity data
    base: EntityBase,

    /// Experience amount (from Java packet data)
    experience: i32,
}

impl ExpOrbEntity {
    /// Create a new experience orb entity
    ///
    /// The `experience` parameter comes from the Java ClientboundAddExperienceOrbPacket.
    pub fn new(geyser_id: u64, experience: i32) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
            experience,
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f, experience: i32) -> Self {
        let entity = Self::new(geyser_id, experience);
        entity.base.set_position(position);
        entity
    }

    /// Get the experience amount
    pub fn experience(&self) -> i32 {
        self.experience
    }

    /// Set the experience amount
    pub fn set_experience(&mut self, experience: i32) {
        self.experience = experience;
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    ///
    /// Sets TRADE_EXPERIENCE (id=101) to 1 as per Java Geyser.
    /// This makes the experience orb display correctly.
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Start with base entity data
        let mut data = self.base.build_entity_data();

        // Add TRADE_EXPERIENCE (id=101) = 1
        // This is required for proper exp orb visual display on Bedrock
        data.entries.insert(101, EntityDataValue::Int(1));

        data
    }
}

impl Entity for ExpOrbEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:xp_orb"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_exp_orb_creation() {
        let orb = ExpOrbEntity::new(123, 5);
        assert_eq!(orb.geyser_id(), 123);
        assert_eq!(orb.experience(), 5);
        assert_eq!(orb.bedrock_entity_type(), "minecraft:xp_orb");
    }

    #[test]
    fn test_exp_orb_with_position() {
        let pos = Vec3f::new(10.0, 64.0, -20.5);
        let orb = ExpOrbEntity::with_position(456, pos, 10);
        assert_eq!(orb.position().x, 10.0);
        assert_eq!(orb.position().y, 64.0);
        assert_eq!(orb.position().z, -20.5);
        assert_eq!(orb.experience(), 10);
    }

    #[test]
    fn test_entity_data_contains_trade_experience() {
        let orb = ExpOrbEntity::new(1, 5);
        let data = orb.build_entity_data();

        // Check that TRADE_EXPERIENCE (id=101) is set to 1
        use bedrock_protocol_rs::types::EntityDataValue;
        assert!(matches!(data.entries.get(&101), Some(EntityDataValue::Int(1))));
    }
}
