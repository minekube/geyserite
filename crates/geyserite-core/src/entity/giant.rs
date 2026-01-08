//! Giant entity - oversized zombie-like mob
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/GiantEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/GiantEntity.java
//!
//! Giants are large unused mobs that look like giant zombies.

use super::base::{Entity, EntityBase, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for scale
const ENTITY_DATA_SCALE: u32 = 38; // EntityDataTypes.SCALE

/// Giant entity
///
/// Giants are oversized zombie mobs that are mostly unused in vanilla Minecraft.
pub struct GiantEntity {
    /// The monster entity this giant wraps
    monster: MonsterEntity,
}

impl GiantEntity {
    /// Create a new giant entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:zombie"),
        };
        entity.init_giant();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:zombie", position),
        };
        entity.init_giant();
        entity
    }

    /// Initialize giant metadata
    fn init_giant(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Giants are scaled up 6x compared to normal zombies
        self.monster.base().set_entity_data(
            ENTITY_DATA_SCALE,
            EntityDataValue::Float(6.0),
        );
    }

    /// Check if this is an enemy (always true for giant)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for GiantEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for GiantEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        // Giants use zombie model scaled up
        "minecraft:zombie"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_giant_creation() {
        let giant = GiantEntity::new(123);
        assert_eq!(giant.geyser_id(), 123);
        assert_eq!(giant.bedrock_entity_type(), "minecraft:zombie");
        assert!(giant.is_enemy());
    }

    #[test]
    fn test_giant_scale() {
        let giant = GiantEntity::new(1);

        let data = giant.build_entity_data();
        if let Some(EntityDataValue::Float(scale)) = data.entries.get(&ENTITY_DATA_SCALE) {
            assert!((*scale - 6.0).abs() < 0.001, "Expected scale 6.0, got {}", scale);
        } else {
            panic!("Expected scale to be set");
        }
    }

    #[test]
    fn test_giant_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let giant = GiantEntity::with_position(333, pos);
        assert_eq!(giant.position().x, 100.0);
        assert_eq!(giant.position().y, 64.0);
        assert_eq!(giant.position().z, -50.0);
    }
}
