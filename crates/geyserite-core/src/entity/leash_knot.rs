//! Leash knot entity
//!
//! Ported from: org/geysermc/geyser/entity/type/LeashKnotEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/LeashKnotEntity.java
//!
//! Represents a leash knot attached to a fence for leashing mobs.

use super::base::{Entity, EntityBase, Vec3f};
use super::mob::InteractionResult;

/// Leash knot entity
///
/// A leash knot is placed on a fence when a mob is leashed to it.
/// The position needs to be offset slightly for correct display on Bedrock.
pub struct LeashKnotEntity {
    /// Base entity data
    base: EntityBase,
}

impl LeashKnotEntity {
    /// Create a new leash knot entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            base: EntityBase::new(geyser_id),
        }
    }

    /// Create with position (applies offset)
    ///
    /// Java sends incorrect position by default, so we offset it.
    /// Offset is (0.5, 0.25, 0.5).
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        // Apply the offset for correct visual positioning
        let offset_pos = Vec3f::new(position.x + 0.5, position.y + 0.25, position.z + 0.5);
        entity.base.set_position(offset_pos);
        entity
    }

    /// Handle player interaction with the leash knot
    ///
    /// Based on Java's interact(Hand) method.
    /// Interacting with a leash knot unleashes the mob.
    pub fn interact(&self) -> InteractionResult {
        // Un-leashing the knot
        InteractionResult::Success
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Entity for LeashKnotEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:leash_knot"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_leash_knot_creation() {
        let knot = LeashKnotEntity::new(123);
        assert_eq!(knot.geyser_id(), 123);
        assert_eq!(knot.bedrock_entity_type(), "minecraft:leash_knot");
    }

    #[test]
    fn test_leash_knot_with_position_applies_offset() {
        let pos = Vec3f::new(10.0, 64.0, -20.0);
        let knot = LeashKnotEntity::with_position(456, pos);

        // Position should have offset applied
        assert_eq!(knot.position().x, 10.5);
        assert_eq!(knot.position().y, 64.25);
        assert_eq!(knot.position().z, -19.5);
    }

    #[test]
    fn test_interact() {
        let knot = LeashKnotEntity::new(1);
        let result = knot.interact();
        assert!(matches!(result, InteractionResult::Success));
    }
}
