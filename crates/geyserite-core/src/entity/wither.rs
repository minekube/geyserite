//! Wither entity - the wither boss
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/WitherEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/WitherEntity.java
//!
//! The Wither is a boss mob that shoots exploding skulls.

use super::base::{Entity, EntityBase, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for wither aerial attack
const ENTITY_DATA_WITHER_AERIAL_ATTACK: u32 = 36; // EntityDataTypes.WITHER_AERIAL_ATTACK

/// Entity data type ID for wither target A (center head)
const ENTITY_DATA_WITHER_TARGET_A: u32 = 33; // EntityDataTypes.WITHER_TARGET_A

/// Entity data type ID for wither target B (left head)
const ENTITY_DATA_WITHER_TARGET_B: u32 = 34; // EntityDataTypes.WITHER_TARGET_B

/// Entity data type ID for wither target C (right head)
const ENTITY_DATA_WITHER_TARGET_C: u32 = 35; // EntityDataTypes.WITHER_TARGET_C

/// Entity data type ID for wither invulnerable ticks
const ENTITY_DATA_WITHER_INVULNERABLE_TICKS: u32 = 37; // EntityDataTypes.WITHER_INVULNERABLE_TICKS

/// Wither entity
///
/// The Wither is a boss mob that has three heads and shoots skulls.
pub struct WitherEntity {
    /// The monster entity this wither wraps
    monster: MonsterEntity,
}

impl WitherEntity {
    /// Create a new wither entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:wither"),
        };
        entity.init_wither();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:wither", position),
        };
        entity.init_wither();
        entity
    }

    /// Initialize wither metadata
    fn init_wither(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.monster.base().set_entity_data(
            ENTITY_DATA_WITHER_AERIAL_ATTACK,
            EntityDataValue::Short(1),
        );
    }

    /// Set wither target 1 (center head)
    ///
    /// Based on Java's setTarget1(IntEntityMetadata).
    pub fn set_target1(&self, target_bedrock_id: Option<u64>) {
        self.set_target_id(ENTITY_DATA_WITHER_TARGET_A, target_bedrock_id);
    }

    /// Set wither target 2 (left head)
    ///
    /// Based on Java's setTarget2(IntEntityMetadata).
    pub fn set_target2(&self, target_bedrock_id: Option<u64>) {
        self.set_target_id(ENTITY_DATA_WITHER_TARGET_B, target_bedrock_id);
    }

    /// Set wither target 3 (right head)
    ///
    /// Based on Java's setTarget3(IntEntityMetadata).
    pub fn set_target3(&self, target_bedrock_id: Option<u64>) {
        self.set_target_id(ENTITY_DATA_WITHER_TARGET_C, target_bedrock_id);
    }

    /// Set target ID for one of the wither's heads
    fn set_target_id(&self, entity_data: u32, target_bedrock_id: Option<u64>) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let target_eid = target_bedrock_id.map(|id| id as i64).unwrap_or(0);
        self.monster
            .base()
            .set_entity_data(entity_data, EntityDataValue::Long(target_eid));
    }

    /// Set invulnerable ticks (spawning animation)
    ///
    /// Based on Java's setInvulnerableTicks(IntEntityMetadata).
    /// The wither has a spawning animation during which it's invulnerable.
    pub fn set_invulnerable_ticks(&self, ticks: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.monster.base().set_entity_data(
            ENTITY_DATA_WITHER_INVULNERABLE_TICKS,
            EntityDataValue::Int(ticks),
        );

        // Show the shield for the first few seconds of spawning (like Java)
        // When ticks >= 165, show shield (aerial_attack = 0), otherwise don't (aerial_attack = 1)
        let aerial_attack: i16 = if ticks >= 165 { 0 } else { 1 };
        self.monster.base().set_entity_data(
            ENTITY_DATA_WITHER_AERIAL_ATTACK,
            EntityDataValue::Short(aerial_attack),
        );
    }

    /// Check if this is an enemy (always true for wither)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for WitherEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for WitherEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:wither"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_wither_creation() {
        let wither = WitherEntity::new(123);
        assert_eq!(wither.geyser_id(), 123);
        assert_eq!(wither.bedrock_entity_type(), "minecraft:wither");
        assert!(wither.is_enemy());

        // Check aerial attack is initialized
        let data = wither.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_AERIAL_ATTACK),
            Some(EntityDataValue::Short(1))
        ));
    }

    #[test]
    fn test_wither_targets() {
        let wither = WitherEntity::new(1);

        // Set targets
        wither.set_target1(Some(100));
        wither.set_target2(Some(200));
        wither.set_target3(Some(300));

        let data = wither.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_TARGET_A),
            Some(EntityDataValue::Long(100))
        ));
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_TARGET_B),
            Some(EntityDataValue::Long(200))
        ));
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_TARGET_C),
            Some(EntityDataValue::Long(300))
        ));

        // Clear targets
        wither.set_target1(None);
        let data = wither.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_TARGET_A),
            Some(EntityDataValue::Long(0))
        ));
    }

    #[test]
    fn test_wither_invulnerable_ticks() {
        let wither = WitherEntity::new(1);

        // High ticks - shield showing
        wither.set_invulnerable_ticks(200);
        let data = wither.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_INVULNERABLE_TICKS),
            Some(EntityDataValue::Int(200))
        ));
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_AERIAL_ATTACK),
            Some(EntityDataValue::Short(0))
        ));

        // Low ticks - shield not showing
        wither.set_invulnerable_ticks(100);
        let data = wither.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_INVULNERABLE_TICKS),
            Some(EntityDataValue::Int(100))
        ));
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_WITHER_AERIAL_ATTACK),
            Some(EntityDataValue::Short(1))
        ));
    }

    #[test]
    fn test_wither_with_position() {
        let pos = Vec3f::new(100.0, 80.0, -50.0);
        let wither = WitherEntity::with_position(333, pos);
        assert_eq!(wither.position().x, 100.0);
        assert_eq!(wither.position().y, 80.0);
        assert_eq!(wither.position().z, -50.0);
    }
}
