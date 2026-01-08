//! Ender crystal entity
//!
//! Ported from: org/geysermc/geyser/entity/type/EnderCrystalEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/EnderCrystalEntity.java
//!
//! Represents an end crystal used to heal the Ender Dragon or for decoration.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};

/// Entity data type ID for block target position
const ENTITY_DATA_BLOCK_TARGET_POS: u32 = 81; // EntityDataTypes.BLOCK_TARGET_POS

/// Ender crystal entity
///
/// End crystals display a beam to their target block position and can
/// heal the Ender Dragon when placed on obsidian towers.
pub struct EnderCrystalEntity {
    /// Base entity data
    base: EntityBase,

    /// Block target position for the beam (or None if no beam)
    block_target: Option<(i32, i32, i32)>,
}

impl EnderCrystalEntity {
    /// Create a new ender crystal entity
    pub fn new(geyser_id: u64) -> Self {
        let base = EntityBase::new(geyser_id);

        // Bedrock 1.16.100+ - prevents the entity from appearing on fire when fire is underneath
        base.set_flag(EntityFlag::FireImmune, true);

        Self {
            base,
            block_target: None,
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self::new(geyser_id);
        entity.base.set_position(position);
        entity
    }

    /// Set the block target for the beam
    ///
    /// Based on Java's setBlockTarget(EntityMetadata).
    /// When set to Some(pos), shows a beam to that block position.
    /// When set to None, hides the beam.
    pub fn set_block_target(&mut self, target: Option<(i32, i32, i32)>) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.block_target = target;

        let (x, y, z) = target.unwrap_or((0, 0, 0));
        self.base.set_entity_data(
            ENTITY_DATA_BLOCK_TARGET_POS,
            EntityDataValue::Vector3i(x, y, z),
        );
    }

    /// Get the current block target
    pub fn block_target(&self) -> Option<(i32, i32, i32)> {
        self.block_target
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.base.build_entity_data()
    }
}

impl Entity for EnderCrystalEntity {
    fn base(&self) -> &EntityBase {
        &self.base
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:ender_crystal"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ender_crystal_creation() {
        let crystal = EnderCrystalEntity::new(123);
        assert_eq!(crystal.geyser_id(), 123);
        assert_eq!(crystal.bedrock_entity_type(), "minecraft:ender_crystal");
        assert!(crystal.block_target().is_none());

        // Should have FIRE_IMMUNE flag set
        assert!(crystal.base.get_flag(EntityFlag::FireImmune));
    }

    #[test]
    fn test_ender_crystal_with_position() {
        let pos = Vec3f::new(0.0, 100.0, 0.0);
        let crystal = EnderCrystalEntity::with_position(456, pos);
        assert_eq!(crystal.position().x, 0.0);
        assert_eq!(crystal.position().y, 100.0);
        assert_eq!(crystal.position().z, 0.0);
    }

    #[test]
    fn test_set_block_target() {
        let mut crystal = EnderCrystalEntity::new(1);

        // Set a block target
        crystal.set_block_target(Some((0, 128, 0)));
        assert_eq!(crystal.block_target(), Some((0, 128, 0)));

        // Clear the block target
        crystal.set_block_target(None);
        assert!(crystal.block_target().is_none());
    }

    #[test]
    fn test_entity_data_contains_target() {
        let mut crystal = EnderCrystalEntity::new(1);
        crystal.set_block_target(Some((10, 20, 30)));
        let data = crystal.build_entity_data();

        use bedrock_protocol_rs::types::EntityDataValue;
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_BLOCK_TARGET_POS),
            Some(EntityDataValue::Vector3i(10, 20, 30))
        ));
    }
}
