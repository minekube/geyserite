//! Piglin entities - Nether hostile mobs
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/BasePiglinEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/BasePiglinEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/monster/PiglinEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/PiglinEntity.java
//!
//! Piglins are Nether mobs that can barter with players.

use std::sync::atomic::{AtomicBool, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for scale
const ENTITY_DATA_SCALE: u32 = 38; // EntityDataTypes.SCALE

/// Entity data type ID for target entity ID
const ENTITY_DATA_TARGET_EID: u32 = 5; // EntityDataTypes.TARGET_EID

/// Entity data type ID for block (used for melee attack animation)
const ENTITY_DATA_BLOCK: u32 = 6; // EntityDataTypes.BLOCK

/// Entity data type ID for charge amount
const ENTITY_DATA_CHARGE_AMOUNT: u32 = 79; // EntityDataTypes.CHARGE_AMOUNT

/// Base piglin entity
///
/// Base class for Piglin and Piglin Brute entities.
pub struct BasePiglinEntity {
    /// The monster entity this piglin wraps
    monster: MonsterEntity,
    /// Whether immune to zombification
    is_immune_to_zombification: AtomicBool,
    /// Whether the piglin is in a safe dimension
    in_piglin_safe_dimension: AtomicBool,
}

impl BasePiglinEntity {
    /// Create a new base piglin entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::new(geyser_id, entity_type),
            is_immune_to_zombification: AtomicBool::new(false),
            in_piglin_safe_dimension: AtomicBool::new(true), // Assume nether by default
        };
        entity.init_piglin();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        let mut entity = Self {
            monster: MonsterEntity::with_position(geyser_id, entity_type, position),
            is_immune_to_zombification: AtomicBool::new(false),
            in_piglin_safe_dimension: AtomicBool::new(true),
        };
        entity.init_piglin();
        entity
    }

    /// Initialize piglin metadata
    fn init_piglin(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // BLOCK needed for melee attack animation (set to a non-zero block)
        self.monster.base().set_entity_data(
            ENTITY_DATA_BLOCK,
            EntityDataValue::Int(1),
        );
        self.monster.base().set_flag(EntityFlag::Shaking, self.is_shaking());
    }

    /// Set mob flags from Java metadata
    ///
    /// Based on Java's setMobFlags(ByteEntityMetadata).
    /// Bit 2: Is aggressive
    pub fn set_mob_flags(&self, flags: u8, player_geyser_id: u64) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let aggressive = (flags & 0x04) == 0x04;
        let target_eid = if aggressive { player_geyser_id as i64 } else { 0 };
        self.monster.base().set_entity_data(
            ENTITY_DATA_TARGET_EID,
            EntityDataValue::Long(target_eid),
        );
    }

    /// Set whether the piglin is immune to zombification
    ///
    /// Based on Java's setImmuneToZombification(BooleanEntityMetadata).
    pub fn set_immune_to_zombification(&self, immune: bool) {
        self.is_immune_to_zombification.store(immune, Ordering::Relaxed);
        self.monster.base().set_flag(EntityFlag::Shaking, self.is_shaking());
    }

    /// Check if immune to zombification
    pub fn is_immune_to_zombification(&self) -> bool {
        self.is_immune_to_zombification.load(Ordering::Relaxed)
    }

    /// Set whether the piglin is in a piglin-safe dimension (Nether)
    pub fn set_in_piglin_safe_dimension(&self, safe: bool) {
        self.in_piglin_safe_dimension.store(safe, Ordering::Relaxed);
        self.monster.base().set_flag(EntityFlag::Shaking, self.is_shaking());
    }

    /// Check if the piglin is shaking (zombifying)
    pub fn is_shaking(&self) -> bool {
        let immune = self.is_immune_to_zombification.load(Ordering::Relaxed);
        let safe = self.in_piglin_safe_dimension.load(Ordering::Relaxed);
        !immune && !safe
    }

    /// Whether this entity uses arm swing attack animation
    pub fn use_arm_swing_attack(&self) -> bool {
        true
    }

    /// Check if this is an enemy (always true for piglin)
    pub fn is_enemy(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for BasePiglinEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for BasePiglinEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.monster.bedrock_entity_type()
    }
}

/// Piglin entity
///
/// Piglins are Nether mobs that can barter with gold.
pub struct PiglinEntity {
    /// Base piglin entity
    piglin: BasePiglinEntity,
    /// Whether the piglin is a baby
    is_baby: AtomicBool,
    /// Whether the piglin is charging a crossbow
    is_charging_crossbow: AtomicBool,
    /// Whether the piglin is dancing
    is_dancing: AtomicBool,
}

impl PiglinEntity {
    /// Create a new piglin entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            piglin: BasePiglinEntity::new(geyser_id, "minecraft:piglin"),
            is_baby: AtomicBool::new(false),
            is_charging_crossbow: AtomicBool::new(false),
            is_dancing: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            piglin: BasePiglinEntity::with_position(geyser_id, "minecraft:piglin", position),
            is_baby: AtomicBool::new(false),
            is_charging_crossbow: AtomicBool::new(false),
            is_dancing: AtomicBool::new(false),
        }
    }

    /// Set whether this is a baby piglin
    ///
    /// Based on Java's setBaby(BooleanEntityMetadata).
    pub fn set_baby(&self, is_baby: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.is_baby.store(is_baby, Ordering::Relaxed);

        let scale = if is_baby { 0.55 } else { 1.0 };
        self.piglin.monster.base().set_entity_data(
            ENTITY_DATA_SCALE,
            EntityDataValue::Float(scale),
        );
        self.piglin.monster.base().set_flag(EntityFlag::Baby, is_baby);
    }

    /// Check if this is a baby piglin
    pub fn is_baby(&self) -> bool {
        self.is_baby.load(Ordering::Relaxed)
    }

    /// Set whether the piglin is charging a crossbow
    ///
    /// Based on Java's setChargingCrossbow(BooleanEntityMetadata).
    pub fn set_charging_crossbow(&self, charging: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.is_charging_crossbow.store(charging, Ordering::Relaxed);
        self.piglin.monster.base().set_flag(EntityFlag::Charging, charging);

        let charge_amount: i8 = if charging { 64 } else { 0 };
        self.piglin.monster.base().set_entity_data(
            ENTITY_DATA_CHARGE_AMOUNT,
            EntityDataValue::Byte(charge_amount),
        );
    }

    /// Check if the piglin is charging a crossbow
    pub fn is_charging_crossbow(&self) -> bool {
        self.is_charging_crossbow.load(Ordering::Relaxed)
    }

    /// Set whether the piglin is dancing
    ///
    /// Based on Java's setDancing(BooleanEntityMetadata).
    pub fn set_dancing(&self, dancing: bool) {
        self.is_dancing.store(dancing, Ordering::Relaxed);
        self.piglin.monster.base().set_flag(EntityFlag::Dancing, dancing);
    }

    /// Check if the piglin is dancing
    pub fn is_dancing(&self) -> bool {
        self.is_dancing.load(Ordering::Relaxed)
    }

    /// Set whether the piglin is admiring (holding gold)
    pub fn set_admiring(&self, admiring: bool) {
        self.piglin.monster.base().set_flag(EntityFlag::Admiring, admiring);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.piglin.build_entity_data()
    }
}

impl Leashable for PiglinEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.piglin.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.piglin.leash_holder_bedrock_id()
    }
}

impl Entity for PiglinEntity {
    fn base(&self) -> &EntityBase {
        self.piglin.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:piglin"
    }
}

/// Piglin Brute entity
///
/// Piglin Brutes are stronger variants that don't barter.
pub struct PiglinBruteEntity {
    /// Base piglin entity
    piglin: BasePiglinEntity,
}

impl PiglinBruteEntity {
    /// Create a new piglin brute entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            piglin: BasePiglinEntity::new(geyser_id, "minecraft:piglin_brute"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            piglin: BasePiglinEntity::with_position(geyser_id, "minecraft:piglin_brute", position),
        }
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.piglin.build_entity_data()
    }
}

impl Leashable for PiglinBruteEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.piglin.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.piglin.leash_holder_bedrock_id()
    }
}

impl Entity for PiglinBruteEntity {
    fn base(&self) -> &EntityBase {
        self.piglin.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:piglin_brute"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_base_piglin_creation() {
        let piglin = BasePiglinEntity::new(123, "minecraft:piglin");
        assert_eq!(piglin.geyser_id(), 123);
        assert!(piglin.is_enemy());
        assert!(piglin.use_arm_swing_attack());
    }

    #[test]
    fn test_piglin_creation() {
        let piglin = PiglinEntity::new(456);
        assert_eq!(piglin.geyser_id(), 456);
        assert_eq!(piglin.bedrock_entity_type(), "minecraft:piglin");
        assert!(!piglin.is_baby());
        assert!(!piglin.is_dancing());
    }

    #[test]
    fn test_piglin_baby() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let piglin = PiglinEntity::new(1);
        piglin.set_baby(true);

        assert!(piglin.is_baby());
        let data = piglin.build_entity_data();
        if let Some(EntityDataValue::Float(scale)) = data.entries.get(&ENTITY_DATA_SCALE) {
            assert!((*scale - 0.55).abs() < 0.001, "Expected scale ~0.55, got {}", scale);
        }
    }

    #[test]
    fn test_piglin_dancing() {
        let piglin = PiglinEntity::new(1);

        piglin.set_dancing(true);
        assert!(piglin.is_dancing());
        assert!(piglin.piglin.monster.base().get_flag(EntityFlag::Dancing));

        piglin.set_dancing(false);
        assert!(!piglin.is_dancing());
    }

    #[test]
    fn test_piglin_charging() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let piglin = PiglinEntity::new(1);
        piglin.set_charging_crossbow(true);

        assert!(piglin.is_charging_crossbow());
        let data = piglin.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_CHARGE_AMOUNT),
            Some(EntityDataValue::Byte(64))
        ));
    }

    #[test]
    fn test_piglin_zombification_shaking() {
        let piglin = BasePiglinEntity::new(1, "minecraft:piglin");

        // In nether (safe), should not shake
        piglin.set_in_piglin_safe_dimension(true);
        piglin.set_immune_to_zombification(false);
        assert!(!piglin.is_shaking());

        // Not in nether (unsafe), not immune, should shake
        piglin.set_in_piglin_safe_dimension(false);
        assert!(piglin.is_shaking());

        // Not in nether but immune, should not shake
        piglin.set_immune_to_zombification(true);
        assert!(!piglin.is_shaking());
    }

    #[test]
    fn test_piglin_brute_creation() {
        let brute = PiglinBruteEntity::new(789);
        assert_eq!(brute.geyser_id(), 789);
        assert_eq!(brute.bedrock_entity_type(), "minecraft:piglin_brute");
    }

    #[test]
    fn test_piglin_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let piglin = PiglinEntity::with_position(333, pos);
        assert_eq!(piglin.position().x, 100.0);
        assert_eq!(piglin.position().y, 64.0);
        assert_eq!(piglin.position().z, -50.0);
    }
}
