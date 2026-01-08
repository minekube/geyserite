//! Falling block entity
//!
//! Ported from: org/geysermc/geyser/entity/type/FallingBlockEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/FallingBlockEntity.java
//!
//! Represents a falling sand, gravel, or other block entity.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};

/// Entity data type ID for the block state
const ENTITY_DATA_BLOCK: u32 = 77; // EntityDataTypes.BLOCK

/// Falling block entity
///
/// When a block (like sand or gravel) falls, it becomes this entity type
/// and converts back to a block when landing.
pub struct FallingBlockEntity {
    /// Base entity data
    base: EntityBase,

    /// Bedrock block runtime ID for display
    bedrock_block_id: i32,
}

impl FallingBlockEntity {
    /// Create a new falling block entity
    ///
    /// `bedrock_block_id` should be the Bedrock block runtime ID from block mappings.
    pub fn new(geyser_id: u64, bedrock_block_id: i32) -> Self {
        let base = EntityBase::new(geyser_id);

        // Set the block state in entity data
        use bedrock_protocol_rs::types::EntityDataValue;
        base.set_entity_data(ENTITY_DATA_BLOCK, EntityDataValue::Int(bedrock_block_id));

        Self {
            base,
            bedrock_block_id,
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f, bedrock_block_id: i32) -> Self {
        let entity = Self::new(geyser_id, bedrock_block_id);
        entity.base.set_position(position);
        entity
    }

    /// Get the Bedrock block ID
    pub fn bedrock_block_id(&self) -> i32 {
        self.bedrock_block_id
    }

    /// Set gravity behavior
    ///
    /// Based on Java's setGravity(BooleanEntityMetadata).
    /// When no_gravity is true, also sets NO_AI flag to prevent movement.
    pub fn set_no_gravity(&self, no_gravity: bool) {
        // Set the standard gravity flag
        self.base.set_flag(EntityFlag::HasGravity, !no_gravity);

        // Set NO_AI flag based on no gravity to prevent movement
        self.base.set_flag(EntityFlag::NoAi, no_gravity);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Entity for FallingBlockEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:falling_block"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_falling_block_creation() {
        let block = FallingBlockEntity::new(123, 42);
        assert_eq!(block.geyser_id(), 123);
        assert_eq!(block.bedrock_entity_type(), "minecraft:falling_block");
        assert_eq!(block.bedrock_block_id(), 42);
    }

    #[test]
    fn test_falling_block_with_position() {
        let pos = Vec3f::new(10.0, 64.0, -20.5);
        let block = FallingBlockEntity::with_position(456, pos, 100);
        assert_eq!(block.position().x, 10.0);
        assert_eq!(block.position().y, 64.0);
        assert_eq!(block.position().z, -20.5);
        assert_eq!(block.bedrock_block_id(), 100);
    }

    #[test]
    fn test_no_gravity() {
        let block = FallingBlockEntity::new(1, 42);

        // When no_gravity is set to true, NO_AI should also be true
        block.set_no_gravity(true);
        assert!(block.base.get_flag(EntityFlag::NoAi));
        assert!(!block.base.get_flag(EntityFlag::HasGravity));

        // When no_gravity is set to false, NO_AI should also be false
        block.set_no_gravity(false);
        assert!(!block.base.get_flag(EntityFlag::NoAi));
        assert!(block.base.get_flag(EntityFlag::HasGravity));
    }

    #[test]
    fn test_entity_data_contains_block() {
        let block = FallingBlockEntity::new(1, 42);
        let data = block.build_entity_data();

        // Check that BLOCK entity data is set
        use bedrock_protocol_rs::types::EntityDataValue;
        assert!(matches!(data.entries.get(&ENTITY_DATA_BLOCK), Some(EntityDataValue::Int(42))));
    }
}
