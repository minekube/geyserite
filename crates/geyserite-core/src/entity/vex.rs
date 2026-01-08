//! Vex entity - small flying hostile mob summoned by evokers
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/VexEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/VexEntity.java
//!
//! Vexes are small flying mobs that can phase through blocks.

use super::base::{Entity, EntityBase, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for target entity ID
const ENTITY_DATA_TARGET_EID: u32 = 5; // EntityDataTypes.TARGET_EID

/// Vex entity
///
/// Vexes are small hostile flying mobs summoned by evokers.
pub struct VexEntity {
    /// The monster entity this vex wraps
    monster: MonsterEntity,
}

impl VexEntity {
    /// Create a new vex entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:vex"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:vex", position),
        }
    }

    /// Set vex flags from Java metadata
    ///
    /// Based on Java's setVexFlags(ByteEntityMetadata).
    /// Bit 0: Is attacking
    pub fn set_vex_flags(&self, flags: u8, player_geyser_id: u64) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Set the target to the player to force the attack animation
        // even if the player isn't the target as we don't get the target on Java
        let attacking = (flags & 0x01) == 0x01;
        let target_eid = if attacking { player_geyser_id as i64 } else { 0 };
        self.monster.base().set_entity_data(
            ENTITY_DATA_TARGET_EID,
            EntityDataValue::Long(target_eid),
        );
    }

    /// Check if this is an enemy (always true for vex)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for VexEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for VexEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:vex"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_vex_creation() {
        let vex = VexEntity::new(123);
        assert_eq!(vex.geyser_id(), 123);
        assert_eq!(vex.bedrock_entity_type(), "minecraft:vex");
        assert!(vex.is_enemy());
    }

    #[test]
    fn test_vex_flags_attacking() {
        let vex = VexEntity::new(1);
        let player_id = 999;

        // Set attacking
        vex.set_vex_flags(0x01, player_id);
        let data = vex.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_TARGET_EID),
            Some(EntityDataValue::Long(999))
        ));

        // Clear attacking
        vex.set_vex_flags(0x00, player_id);
        let data = vex.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_TARGET_EID),
            Some(EntityDataValue::Long(0))
        ));
    }

    #[test]
    fn test_vex_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let vex = VexEntity::with_position(333, pos);
        assert_eq!(vex.position().x, 100.0);
        assert_eq!(vex.position().y, 64.0);
        assert_eq!(vex.position().z, -50.0);
    }
}
