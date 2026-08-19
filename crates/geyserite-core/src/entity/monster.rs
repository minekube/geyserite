//! Monster entity hierarchy - hostile mobs
//!
//! Ported from: org/geysermc/geyser/entity/type/living/CreatureEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/CreatureEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/MonsterEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/MonsterEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/CreeperEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/CreeperEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/SpiderEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/SpiderEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/BlazeEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/BlazeEntity.java
//!
//! CreatureEntity and MonsterEntity form the base for hostile mob entities.

use parking_lot::RwLock;

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::{Leashable, MobEntity};

/// Creature entity base class
///
/// CreatureEntity is the base for mobs with AI that can path-find.
pub struct CreatureEntity {
    /// The mob entity this creature wraps
    mob: MobEntity,
}

impl CreatureEntity {
    /// Create a new creature entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            mob: MobEntity::new(geyser_id, entity_type),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            mob: MobEntity::with_position(geyser_id, entity_type, position),
        }
    }

    /// Get the mob entity base
    pub fn mob(&self) -> &MobEntity {
        &self.mob
    }

    /// Get mutable mob entity base
    pub fn mob_mut(&mut self) -> &mut MobEntity {
        &mut self.mob
    }
}

impl Leashable for CreatureEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }
}

impl Entity for CreatureEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.mob.bedrock_entity_type()
    }
}

/// Monster entity base class
///
/// MonsterEntity is the base for hostile mobs that attack players.
pub struct MonsterEntity {
    /// The creature entity this monster wraps
    creature: CreatureEntity,
}

impl MonsterEntity {
    /// Create a new monster entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            creature: CreatureEntity::new(geyser_id, entity_type),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            creature: CreatureEntity::with_position(geyser_id, entity_type, position),
        }
    }

    /// Get the creature entity base
    pub fn creature(&self) -> &CreatureEntity {
        &self.creature
    }

    /// Get mutable creature entity base
    pub fn creature_mut(&mut self) -> &mut CreatureEntity {
        &mut self.creature
    }

    /// Check if this is an enemy (always true for monsters)
    pub fn is_enemy(&self) -> bool {
        true
    }
}

impl Leashable for MonsterEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.creature.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.creature.leash_holder_bedrock_id()
    }
}

impl Entity for MonsterEntity {
    fn base(&self) -> &EntityBase {
        self.creature.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.creature.bedrock_entity_type()
    }
}

/// Creeper entity
///
/// Creepers are explosive mobs that stalk and explode near players.
/// They can be ignited with flint and steel.
pub struct CreeperEntity {
    /// Base monster entity
    monster: MonsterEntity,

    /// Whether the creeper was ignited by flint and steel
    /// When true, we ignore the swelling metadata since it sends -1
    ignited_by_flint_and_steel: RwLock<bool>,
}

impl CreeperEntity {
    /// Create a new creeper entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:creeper"),
            ignited_by_flint_and_steel: RwLock::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:creeper", position),
            ignited_by_flint_and_steel: RwLock::new(false),
        }
    }

    /// Set the swelling state from Java metadata
    ///
    /// Based on Java's setSwelling(IntEntityMetadata).
    /// If swelling value is 1, the creeper is ignited.
    /// Ignored if the creeper was ignited by flint and steel.
    pub fn set_swelling(&self, swelling: i32) {
        if !*self.ignited_by_flint_and_steel.read() {
            self.monster
                .creature
                .mob
                .base()
                .set_flag(EntityFlag::Ignited, swelling == 1);
        }
    }

    /// Set whether the creeper was ignited by flint and steel
    ///
    /// Based on Java's setIgnited(BooleanEntityMetadata).
    pub fn set_ignited(&self, ignited: bool) {
        *self.ignited_by_flint_and_steel.write() = ignited;
        self.monster
            .creature
            .mob
            .base()
            .set_flag(EntityFlag::Ignited, ignited);
    }

    /// Check if the creeper is ignited
    pub fn is_ignited(&self) -> bool {
        self.monster
            .creature
            .mob
            .base()
            .get_flag(EntityFlag::Ignited)
    }

    /// Check if this is an enemy (always true for creeper)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.creature.mob.base().build_entity_data()
    }
}

impl Leashable for CreeperEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for CreeperEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:creeper"
    }
}

/// Spider entity
///
/// Spiders are hostile mobs that can climb walls.
pub struct SpiderEntity {
    /// Base monster entity
    monster: MonsterEntity,
}

impl SpiderEntity {
    /// Create a new spider entity
    pub fn new(geyser_id: u64) -> Self {
        let entity = Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:spider"),
        };
        entity.initialize_metadata();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let entity = Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:spider", position),
        };
        entity.initialize_metadata();
        entity
    }

    /// Initialize metadata defaults
    ///
    /// Allow red eyes to show when invisible
    fn initialize_metadata(&self) {
        self.monster
            .creature
            .mob
            .base()
            .set_flag(EntityFlag::RenderWhenInvisible, true);
    }

    /// Set spider flags from Java metadata
    ///
    /// Based on Java's setSpiderFlags(ByteEntityMetadata).
    /// Bit 0: Wall climbing
    pub fn set_spider_flags(&self, flags: u8) {
        let climbing = (flags & 0x01) == 0x01;
        self.monster
            .creature
            .mob
            .base()
            .set_flag(EntityFlag::WallClimbing, climbing);
    }

    /// Check if the spider is climbing a wall
    pub fn is_climbing(&self) -> bool {
        self.monster
            .creature
            .mob
            .base()
            .get_flag(EntityFlag::WallClimbing)
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.creature.mob.base().build_entity_data()
    }
}

impl Leashable for SpiderEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for SpiderEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:spider"
    }
}

/// Blaze entity
///
/// Blazes are flying hostile mobs found in Nether fortresses.
/// They have an "on fire" state when attacking.
pub struct BlazeEntity {
    /// Base monster entity
    monster: MonsterEntity,
}

impl BlazeEntity {
    /// Create a new blaze entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:blaze"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:blaze", position),
        }
    }

    /// Set blaze flags from Java metadata
    ///
    /// Based on Java's setBlazeFlags(ByteEntityMetadata).
    /// Bit 0: On fire (charging attack)
    pub fn set_blaze_flags(&self, flags: u8) {
        let on_fire = (flags & 0x01) == 0x01;
        self.monster
            .creature
            .mob
            .base()
            .set_flag(EntityFlag::OnFire, on_fire);
    }

    /// Check if the blaze is on fire (attacking)
    pub fn is_on_fire(&self) -> bool {
        self.monster
            .creature
            .mob
            .base()
            .get_flag(EntityFlag::OnFire)
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.creature.mob.base().build_entity_data()
    }
}

impl Leashable for BlazeEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for BlazeEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:blaze"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_creature_creation() {
        let creature = CreatureEntity::new(123, "minecraft:cow");
        assert_eq!(creature.geyser_id(), 123);
    }

    #[test]
    fn test_monster_creation() {
        let monster = MonsterEntity::new(456, "minecraft:zombie");
        assert_eq!(monster.geyser_id(), 456);
        assert!(monster.is_enemy());
    }

    #[test]
    fn test_monster_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let monster = MonsterEntity::with_position(789, "minecraft:skeleton", pos);
        assert_eq!(monster.position().x, 100.0);
        assert_eq!(monster.position().y, 64.0);
        assert_eq!(monster.position().z, -50.0);
    }

    #[test]
    fn test_monster_can_be_leashed() {
        let monster = MonsterEntity::new(1, "minecraft:creeper");
        // Monsters can be leashed by default (inherits from MobEntity)
        assert!(monster.can_be_leashed());
    }

    #[test]
    fn test_creeper_creation() {
        let creeper = CreeperEntity::new(456);
        assert_eq!(creeper.geyser_id(), 456);
        assert_eq!(creeper.bedrock_entity_type(), "minecraft:creeper");
        assert!(creeper.is_enemy());
        assert!(!creeper.is_ignited());
    }

    #[test]
    fn test_creeper_swelling() {
        let creeper = CreeperEntity::new(1);

        // Set swelling to 1 - should ignite
        creeper.set_swelling(1);
        assert!(creeper.is_ignited());

        // Set swelling to 0 - should not be ignited
        creeper.set_swelling(0);
        assert!(!creeper.is_ignited());
    }

    #[test]
    fn test_creeper_ignited_by_flint_and_steel() {
        let creeper = CreeperEntity::new(1);

        // Ignite by flint and steel
        creeper.set_ignited(true);
        assert!(creeper.is_ignited());

        // Swelling should be ignored now
        creeper.set_swelling(-1);
        assert!(creeper.is_ignited()); // Still ignited!

        // Un-ignite
        creeper.set_ignited(false);
        assert!(!creeper.is_ignited());
    }

    #[test]
    fn test_spider_creation() {
        let spider = SpiderEntity::new(456);
        assert_eq!(spider.geyser_id(), 456);
        assert_eq!(spider.bedrock_entity_type(), "minecraft:spider");
        assert!(!spider.is_climbing());
    }

    #[test]
    fn test_spider_climbing() {
        let spider = SpiderEntity::new(1);

        // Set climbing flag
        spider.set_spider_flags(0x01);
        assert!(spider.is_climbing());

        // Clear climbing flag
        spider.set_spider_flags(0x00);
        assert!(!spider.is_climbing());
    }

    #[test]
    fn test_blaze_creation() {
        let blaze = BlazeEntity::new(456);
        assert_eq!(blaze.geyser_id(), 456);
        assert_eq!(blaze.bedrock_entity_type(), "minecraft:blaze");
        assert!(!blaze.is_on_fire());
    }

    #[test]
    fn test_blaze_on_fire() {
        let blaze = BlazeEntity::new(1);

        // Set on fire flag
        blaze.set_blaze_flags(0x01);
        assert!(blaze.is_on_fire());

        // Clear on fire flag
        blaze.set_blaze_flags(0x00);
        assert!(!blaze.is_on_fire());
    }
}
