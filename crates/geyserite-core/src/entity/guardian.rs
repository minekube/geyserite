//! Guardian entities - aquatic hostile mobs
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/GuardianEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/GuardianEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ElderGuardianEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/ElderGuardianEntity.java
//!
//! Guardians are hostile aquatic mobs that spawn in ocean monuments.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for target entity ID
const ENTITY_DATA_TARGET_EID: u32 = 5; // EntityDataTypes.TARGET_EID

/// Guardian entity
///
/// Guardians are aquatic hostile mobs that shoot lasers at players.
pub struct GuardianEntity {
    /// The monster entity this guardian wraps
    monster: MonsterEntity,
}

impl GuardianEntity {
    /// Create a new guardian entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, entity_type),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, entity_type, position),
        }
    }

    /// Set guardian target from Java metadata
    ///
    /// Based on Java's setGuardianTarget(IntEntityMetadata).
    /// Sets the entity being targeted by the guardian's laser.
    pub fn set_guardian_target(&self, target_bedrock_id: Option<u64>) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let target_eid = target_bedrock_id.map(|id| id as i64).unwrap_or(0);
        self.monster
            .base()
            .set_entity_data(ENTITY_DATA_TARGET_EID, EntityDataValue::Long(target_eid));
    }

    /// Check if this is an enemy (always true for guardian)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for GuardianEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for GuardianEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.monster.bedrock_entity_type()
    }
}

/// Regular guardian entity
pub struct RegularGuardianEntity {
    /// Base guardian entity
    guardian: GuardianEntity,
}

impl RegularGuardianEntity {
    /// Create a new regular guardian entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            guardian: GuardianEntity::new(geyser_id, "minecraft:guardian"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            guardian: GuardianEntity::with_position(geyser_id, "minecraft:guardian", position),
        }
    }

    /// Set guardian target
    pub fn set_guardian_target(&self, target_bedrock_id: Option<u64>) {
        self.guardian.set_guardian_target(target_bedrock_id);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.guardian.build_entity_data()
    }
}

impl Leashable for RegularGuardianEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.guardian.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.guardian.leash_holder_bedrock_id()
    }
}

impl Entity for RegularGuardianEntity {
    fn base(&self) -> &EntityBase {
        self.guardian.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:guardian"
    }
}

/// Elder guardian entity
///
/// Elder guardians are larger, stronger variants found in ocean monuments.
pub struct ElderGuardianEntity {
    /// Base guardian entity
    guardian: GuardianEntity,
}

impl ElderGuardianEntity {
    /// Create a new elder guardian entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            guardian: GuardianEntity::new(geyser_id, "minecraft:elder_guardian"),
        };
        entity.init_elder();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            guardian: GuardianEntity::with_position(
                geyser_id,
                "minecraft:elder_guardian",
                position,
            ),
        };
        entity.init_elder();
        entity
    }

    /// Initialize elder guardian flags
    fn init_elder(&mut self) {
        // Otherwise it just looks like a normal guardian but bigger
        self.guardian.monster.base().set_flag(EntityFlag::Elder, true);
    }

    /// Set guardian target
    pub fn set_guardian_target(&self, target_bedrock_id: Option<u64>) {
        self.guardian.set_guardian_target(target_bedrock_id);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.guardian.build_entity_data()
    }
}

impl Leashable for ElderGuardianEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.guardian.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.guardian.leash_holder_bedrock_id()
    }
}

impl Entity for ElderGuardianEntity {
    fn base(&self) -> &EntityBase {
        self.guardian.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:elder_guardian"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_guardian_creation() {
        let guardian = RegularGuardianEntity::new(123);
        assert_eq!(guardian.geyser_id(), 123);
        assert_eq!(guardian.bedrock_entity_type(), "minecraft:guardian");
    }

    #[test]
    fn test_guardian_target() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let guardian = RegularGuardianEntity::new(1);

        // Set a target
        guardian.set_guardian_target(Some(456));
        let data = guardian.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_TARGET_EID),
            Some(EntityDataValue::Long(456))
        ));

        // Clear target
        guardian.set_guardian_target(None);
        let data = guardian.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_TARGET_EID),
            Some(EntityDataValue::Long(0))
        ));
    }

    #[test]
    fn test_elder_guardian_creation() {
        let elder = ElderGuardianEntity::new(456);
        assert_eq!(elder.geyser_id(), 456);
        assert_eq!(elder.bedrock_entity_type(), "minecraft:elder_guardian");
        // Check elder flag is set
        assert!(elder.guardian.monster.base().get_flag(EntityFlag::Elder));
    }

    #[test]
    fn test_guardian_with_position() {
        let pos = Vec3f::new(100.0, 30.0, -50.0);
        let guardian = RegularGuardianEntity::with_position(333, pos);
        assert_eq!(guardian.position().x, 100.0);
        assert_eq!(guardian.position().y, 30.0);
        assert_eq!(guardian.position().z, -50.0);
    }
}
