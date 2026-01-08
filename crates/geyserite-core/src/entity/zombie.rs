//! Zombie entities - undead melee mobs
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ZombieEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/ZombieEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ZombieVillagerEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/ZombieVillagerEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/ZombifiedPiglinEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/ZombifiedPiglinEntity.java
//!
//! Zombies are undead hostile mobs that attack in melee.

use std::sync::atomic::{AtomicBool, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for scale
const ENTITY_DATA_SCALE: u32 = 38; // EntityDataTypes.SCALE

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2; // EntityDataTypes.VARIANT

/// Entity data type ID for mark variant
const ENTITY_DATA_MARK_VARIANT: u32 = 26; // EntityDataTypes.MARK_VARIANT

/// Entity data type ID for trade tier
const ENTITY_DATA_TRADE_TIER: u32 = 27; // EntityDataTypes.TRADE_TIER

/// Zombie entity
///
/// Zombies are undead hostile mobs that attack players.
/// They can be baby zombies and can convert to drowned.
pub struct ZombieEntity {
    /// The monster entity this zombie wraps
    monster: MonsterEntity,
    /// Whether the zombie is converting to a drowned
    converting_to_drowned: AtomicBool,
    /// Whether the zombie is a baby
    is_baby: AtomicBool,
}

impl ZombieEntity {
    /// Create a new zombie entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, entity_type),
            converting_to_drowned: AtomicBool::new(false),
            is_baby: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, entity_type, position),
            converting_to_drowned: AtomicBool::new(false),
            is_baby: AtomicBool::new(false),
        }
    }

    /// Set whether this is a baby zombie
    ///
    /// Based on Java's setZombieBaby(BooleanEntityMetadata).
    pub fn set_zombie_baby(&self, is_baby: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.is_baby.store(is_baby, Ordering::Relaxed);

        let scale = if is_baby { 0.55 } else { 1.0 };
        self.monster
            .base()
            .set_entity_data(ENTITY_DATA_SCALE, EntityDataValue::Float(scale));
        self.monster.base().set_flag(EntityFlag::Baby, is_baby);
    }

    /// Check if this is a baby zombie
    pub fn is_baby(&self) -> bool {
        self.is_baby.load(Ordering::Relaxed)
    }

    /// Set whether the zombie is converting to a drowned
    ///
    /// Based on Java's setConvertingToDrowned(BooleanEntityMetadata).
    pub fn set_converting_to_drowned(&self, converting: bool) {
        self.converting_to_drowned.store(converting, Ordering::Relaxed);
        self.monster
            .base()
            .set_flag(EntityFlag::Shaking, self.is_shaking());
    }

    /// Check if the zombie is converting to a drowned
    pub fn is_converting_to_drowned(&self) -> bool {
        self.converting_to_drowned.load(Ordering::Relaxed)
    }

    /// Check if the zombie is shaking
    pub fn is_shaking(&self) -> bool {
        self.is_converting_to_drowned()
    }

    /// Whether this entity uses arm swing attack animation
    pub fn use_arm_swing_attack(&self) -> bool {
        true
    }

    /// Check if this is an enemy (always true for zombie)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for ZombieEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for ZombieEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.monster.bedrock_entity_type()
    }
}

/// Regular zombie entity
pub struct RegularZombieEntity {
    /// Base zombie entity
    zombie: ZombieEntity,
}

impl RegularZombieEntity {
    /// Create a new regular zombie entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            zombie: ZombieEntity::new(geyser_id, "minecraft:zombie"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            zombie: ZombieEntity::with_position(geyser_id, "minecraft:zombie", position),
        }
    }

    /// Set whether this is a baby zombie
    pub fn set_zombie_baby(&self, is_baby: bool) {
        self.zombie.set_zombie_baby(is_baby);
    }

    /// Set whether converting to drowned
    pub fn set_converting_to_drowned(&self, converting: bool) {
        self.zombie.set_converting_to_drowned(converting);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.zombie.build_entity_data()
    }
}

impl Leashable for RegularZombieEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.zombie.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.zombie.leash_holder_bedrock_id()
    }
}

impl Entity for RegularZombieEntity {
    fn base(&self) -> &EntityBase {
        self.zombie.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:zombie"
    }
}

/// Zombie villager entity
///
/// Zombie villagers can be cured back into villagers.
pub struct ZombieVillagerEntity {
    /// Base zombie entity
    zombie: ZombieEntity,
    /// Whether transforming back to villager
    is_transforming: AtomicBool,
}

impl ZombieVillagerEntity {
    /// Create a new zombie villager entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            zombie: ZombieEntity::new(geyser_id, "minecraft:zombie_villager"),
            is_transforming: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            zombie: ZombieEntity::with_position(geyser_id, "minecraft:zombie_villager", position),
            is_transforming: AtomicBool::new(false),
        }
    }

    /// Set whether this is a baby
    pub fn set_zombie_baby(&self, is_baby: bool) {
        self.zombie.set_zombie_baby(is_baby);
    }

    /// Set whether the zombie villager is transforming
    ///
    /// Based on Java's setTransforming(BooleanEntityMetadata).
    pub fn set_transforming(&self, transforming: bool) {
        self.is_transforming.store(transforming, Ordering::Relaxed);
        self.zombie
            .monster
            .base()
            .set_flag(EntityFlag::IsTransforming, transforming);
        self.zombie
            .monster
            .base()
            .set_flag(EntityFlag::Shaking, self.is_shaking());
    }

    /// Check if the zombie villager is transforming
    pub fn is_transforming(&self) -> bool {
        self.is_transforming.load(Ordering::Relaxed)
    }

    /// Set zombie villager data (profession, region, level)
    ///
    /// Based on Java's setZombieVillagerData(EntityMetadata<VillagerData>).
    pub fn set_zombie_villager_data(&self, profession: i32, region: i32, level: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.zombie.monster.base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(profession),
        );
        self.zombie.monster.base().set_entity_data(
            ENTITY_DATA_MARK_VARIANT,
            EntityDataValue::Int(region),
        );
        self.zombie.monster.base().set_entity_data(
            ENTITY_DATA_TRADE_TIER,
            EntityDataValue::Int(level - 1),
        );
    }

    /// Check if the zombie is shaking
    pub fn is_shaking(&self) -> bool {
        self.is_transforming() || self.zombie.is_shaking()
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.zombie.build_entity_data()
    }
}

impl Leashable for ZombieVillagerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.zombie.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.zombie.leash_holder_bedrock_id()
    }
}

impl Entity for ZombieVillagerEntity {
    fn base(&self) -> &EntityBase {
        self.zombie.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:zombie_villager"
    }
}

/// Zombified piglin entity
///
/// Zombified piglins are fire immune and spawn in the Nether.
pub struct ZombifiedPiglinEntity {
    /// Base zombie entity
    zombie: ZombieEntity,
}

impl ZombifiedPiglinEntity {
    /// Create a new zombified piglin entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            zombie: ZombieEntity::new(geyser_id, "minecraft:zombie_pigman"),
        };
        entity.init_flags();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            zombie: ZombieEntity::with_position(geyser_id, "minecraft:zombie_pigman", position),
        };
        entity.init_flags();
        entity
    }

    /// Initialize zombified piglin flags
    fn init_flags(&mut self) {
        self.zombie.monster.base().set_flag(EntityFlag::FireImmune, true);
    }

    /// Set whether this is a baby
    pub fn set_zombie_baby(&self, is_baby: bool) {
        self.zombie.set_zombie_baby(is_baby);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.zombie.build_entity_data()
    }
}

impl Leashable for ZombifiedPiglinEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.zombie.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.zombie.leash_holder_bedrock_id()
    }
}

impl Entity for ZombifiedPiglinEntity {
    fn base(&self) -> &EntityBase {
        self.zombie.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:zombie_pigman"
    }
}

/// Drowned entity
///
/// Drowned are aquatic zombies that spawn in ocean biomes.
pub struct DrownedEntity {
    /// Base zombie entity
    zombie: ZombieEntity,
}

impl DrownedEntity {
    /// Create a new drowned entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            zombie: ZombieEntity::new(geyser_id, "minecraft:drowned"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            zombie: ZombieEntity::with_position(geyser_id, "minecraft:drowned", position),
        }
    }

    /// Set whether this is a baby
    pub fn set_zombie_baby(&self, is_baby: bool) {
        self.zombie.set_zombie_baby(is_baby);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.zombie.build_entity_data()
    }
}

impl Leashable for DrownedEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.zombie.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.zombie.leash_holder_bedrock_id()
    }
}

impl Entity for DrownedEntity {
    fn base(&self) -> &EntityBase {
        self.zombie.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:drowned"
    }
}

/// Husk entity
///
/// Husks are desert zombie variants that inflict hunger.
pub struct HuskEntity {
    /// Base zombie entity
    zombie: ZombieEntity,
}

impl HuskEntity {
    /// Create a new husk entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            zombie: ZombieEntity::new(geyser_id, "minecraft:husk"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            zombie: ZombieEntity::with_position(geyser_id, "minecraft:husk", position),
        }
    }

    /// Set whether this is a baby
    pub fn set_zombie_baby(&self, is_baby: bool) {
        self.zombie.set_zombie_baby(is_baby);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.zombie.build_entity_data()
    }
}

impl Leashable for HuskEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.zombie.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.zombie.leash_holder_bedrock_id()
    }
}

impl Entity for HuskEntity {
    fn base(&self) -> &EntityBase {
        self.zombie.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:husk"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zombie_creation() {
        let zombie = RegularZombieEntity::new(123);
        assert_eq!(zombie.geyser_id(), 123);
        assert_eq!(zombie.bedrock_entity_type(), "minecraft:zombie");
    }

    #[test]
    fn test_zombie_baby() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let zombie = RegularZombieEntity::new(1);
        zombie.set_zombie_baby(true);

        assert!(zombie.zombie.is_baby());
        let data = zombie.build_entity_data();
        if let Some(EntityDataValue::Float(scale)) = data.entries.get(&ENTITY_DATA_SCALE) {
            assert!((*scale - 0.55).abs() < 0.001, "Expected scale ~0.55, got {}", scale);
        }
    }

    #[test]
    fn test_zombie_converting() {
        let zombie = RegularZombieEntity::new(1);
        zombie.set_converting_to_drowned(true);

        assert!(zombie.zombie.is_converting_to_drowned());
        assert!(zombie.zombie.is_shaking());
    }

    #[test]
    fn test_zombie_villager_creation() {
        let villager = ZombieVillagerEntity::new(456);
        assert_eq!(villager.geyser_id(), 456);
        assert_eq!(villager.bedrock_entity_type(), "minecraft:zombie_villager");
    }

    #[test]
    fn test_zombie_villager_transforming() {
        let villager = ZombieVillagerEntity::new(1);
        villager.set_transforming(true);

        assert!(villager.is_transforming());
        assert!(villager.is_shaking());
    }

    #[test]
    fn test_zombified_piglin_creation() {
        let piglin = ZombifiedPiglinEntity::new(789);
        assert_eq!(piglin.geyser_id(), 789);
        assert_eq!(piglin.bedrock_entity_type(), "minecraft:zombie_pigman");
        // Check fire immune flag
        assert!(piglin.zombie.monster.base().get_flag(EntityFlag::FireImmune));
    }

    #[test]
    fn test_drowned_creation() {
        let drowned = DrownedEntity::new(111);
        assert_eq!(drowned.geyser_id(), 111);
        assert_eq!(drowned.bedrock_entity_type(), "minecraft:drowned");
    }

    #[test]
    fn test_husk_creation() {
        let husk = HuskEntity::new(222);
        assert_eq!(husk.geyser_id(), 222);
        assert_eq!(husk.bedrock_entity_type(), "minecraft:husk");
    }

    #[test]
    fn test_zombie_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let zombie = RegularZombieEntity::with_position(333, pos);
        assert_eq!(zombie.position().x, 100.0);
        assert_eq!(zombie.position().y, 64.0);
        assert_eq!(zombie.position().z, -50.0);
    }
}
