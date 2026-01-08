//! Enderman entity - teleporting hostile mob
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/EndermanEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/EndermanEntity.java
//!
//! Endermen are tall hostile mobs that teleport and can carry blocks.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for carried block state
const ENTITY_DATA_CARRY_BLOCK_STATE: u32 = 29; // EntityDataTypes.CARRY_BLOCK_STATE

/// Enderman entity
///
/// Endermen are hostile mobs that teleport and become angry when looked at.
pub struct EndermanEntity {
    /// The monster entity this enderman wraps
    monster: MonsterEntity,
}

impl EndermanEntity {
    /// Create a new enderman entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:enderman"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:enderman", position),
        }
    }

    /// Set carried block from Java metadata
    ///
    /// Based on Java's setCarriedBlock(IntEntityMetadata).
    /// The bedrock_block_id is the Bedrock block runtime ID.
    pub fn set_carried_block(&self, bedrock_block_id: u32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.monster.base().set_entity_data(
            ENTITY_DATA_CARRY_BLOCK_STATE,
            EntityDataValue::Int(bedrock_block_id as i32),
        );
    }

    /// Set whether the enderman is screaming
    ///
    /// Based on Java's setScreaming(BooleanEntityMetadata).
    /// This controls the screaming sound effect.
    /// Note: The actual sound packet sending is handled at translator level.
    pub fn set_screaming(&self, _screaming: bool) {
        // The screaming sound is sent via LevelSoundEventPacket
        // This is handled at the translator level, not here
    }

    /// Set whether the enderman is angry
    ///
    /// Based on Java's setAngry(BooleanEntityMetadata).
    /// This controls the visual "staring/provoked" state.
    pub fn set_angry(&self, angry: bool) {
        self.monster.base().set_flag(EntityFlag::Angry, angry);
    }

    /// Check if the enderman is angry
    pub fn is_angry(&self) -> bool {
        self.monster.base().get_flag(EntityFlag::Angry)
    }

    /// Check if this is an enemy (always true for enderman)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for EndermanEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for EndermanEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:enderman"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enderman_creation() {
        let enderman = EndermanEntity::new(123);
        assert_eq!(enderman.geyser_id(), 123);
        assert_eq!(enderman.bedrock_entity_type(), "minecraft:enderman");
        assert!(enderman.is_enemy());
        assert!(!enderman.is_angry());
    }

    #[test]
    fn test_enderman_angry() {
        let enderman = EndermanEntity::new(1);

        enderman.set_angry(true);
        assert!(enderman.is_angry());

        enderman.set_angry(false);
        assert!(!enderman.is_angry());
    }

    #[test]
    fn test_enderman_carried_block() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let enderman = EndermanEntity::new(1);
        enderman.set_carried_block(12345);

        let data = enderman.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_CARRY_BLOCK_STATE),
            Some(EntityDataValue::Int(12345))
        ));
    }

    #[test]
    fn test_enderman_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let enderman = EndermanEntity::with_position(333, pos);
        assert_eq!(enderman.position().x, 100.0);
        assert_eq!(enderman.position().y, 64.0);
        assert_eq!(enderman.position().z, -50.0);
    }
}
