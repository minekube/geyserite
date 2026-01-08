//! Villager and merchant entities - Villager, WanderingTrader, Allay
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/merchant/AbstractMerchantEntity.java
//! - org/geysermc/geyser/entity/type/living/merchant/VillagerEntity.java
//! - org/geysermc/geyser/entity/type/living/AllayEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::{Leashable, MobEntity};

/// Entity data type IDs
const ENTITY_DATA_VARIANT: u32 = 2;      // EntityDataTypes.VARIANT (profession)
const ENTITY_DATA_MARK_VARIANT: u32 = 16; // EntityDataTypes.MARK_VARIANT (region)
const ENTITY_DATA_TRADE_TIER: u32 = 54;   // EntityDataTypes.TRADE_TIER

/// Java profession ID to Bedrock profession ID mapping
const VILLAGER_PROFESSIONS: [i32; 15] = [
    0,  // NONE -> NONE
    8,  // ARMORER -> ARMORER
    11, // BUTCHER -> BUTCHER
    6,  // CARTOGRAPHER -> CARTOGRAPHER
    7,  // CLERIC -> CLERIC
    1,  // FARMER -> FARMER
    2,  // FISHERMAN -> FISHERMAN
    4,  // FLETCHER -> FLETCHER
    12, // LEATHERWORKER -> LEATHERWORKER
    5,  // LIBRARIAN -> LIBRARIAN
    13, // MASON -> MASON
    14, // NITWIT -> NITWIT
    3,  // SHEPHERD -> SHEPHERD
    10, // TOOLSMITH -> TOOLSMITH
    9,  // WEAPONSMITH -> WEAPONSMITH
];

/// Java villager type (region) to Bedrock mapping
const VILLAGER_REGIONS: [i32; 7] = [
    1, // DESERT -> 1
    2, // JUNGLE -> 2
    0, // PLAINS -> 0
    3, // SAVANNA -> 3
    4, // SNOW -> 4
    5, // SWAMP -> 5
    6, // TAIGA -> 6
];

/// Villager profession
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VillagerProfession {
    #[default]
    None = 0,
    Armorer = 1,
    Butcher = 2,
    Cartographer = 3,
    Cleric = 4,
    Farmer = 5,
    Fisherman = 6,
    Fletcher = 7,
    Leatherworker = 8,
    Librarian = 9,
    Mason = 10,
    Nitwit = 11,
    Shepherd = 12,
    Toolsmith = 13,
    Weaponsmith = 14,
}

/// Villager region/biome type
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VillagerRegion {
    Desert = 0,
    Jungle = 1,
    #[default]
    Plains = 2,
    Savanna = 3,
    Snow = 4,
    Swamp = 5,
    Taiga = 6,
}

/// Abstract merchant entity - base for villagers and wandering traders
///
/// Merchants can trade but cannot be leashed.
pub struct AbstractMerchantEntity {
    /// The mob this merchant wraps
    mob: MobEntity,
}

impl AbstractMerchantEntity {
    /// Create a new abstract merchant entity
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

    /// Get the underlying mob
    pub fn mob(&self) -> &MobEntity {
        &self.mob
    }

    /// Set baby state
    pub fn set_baby(&self, baby: bool) {
        self.mob.base().set_flag(EntityFlag::Baby, baby);
    }

    /// Check if baby
    pub fn is_baby(&self) -> bool {
        self.mob.base().get_flag(EntityFlag::Baby)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.mob.base().build_entity_data()
    }
}

impl Leashable for AbstractMerchantEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false // Merchants cannot be leashed
    }
}

impl Entity for AbstractMerchantEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.mob.bedrock_entity_type()
    }
}

/// Villager entity
///
/// Villagers have professions, trade tiers, and region variants.
pub struct VillagerEntity {
    /// The merchant entity this villager wraps
    merchant: AbstractMerchantEntity,
    /// Profession ID (Bedrock)
    profession: AtomicI32,
    /// Region/biome variant (Bedrock)
    region: AtomicI32,
    /// Trade tier (0-4, Bedrock is 0-indexed while Java is 1-indexed)
    trade_tier: AtomicI32,
    /// Whether this villager can trade
    can_trade_with: AtomicBool,
}

impl VillagerEntity {
    /// Create a new villager entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            merchant: AbstractMerchantEntity::new(geyser_id, "minecraft:villager_v2"),
            profession: AtomicI32::new(0),
            region: AtomicI32::new(0),
            trade_tier: AtomicI32::new(0),
            can_trade_with: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            merchant: AbstractMerchantEntity::with_position(geyser_id, "minecraft:villager_v2", position),
            profession: AtomicI32::new(0),
            region: AtomicI32::new(0),
            trade_tier: AtomicI32::new(0),
            can_trade_with: AtomicBool::new(false),
        }
    }

    /// Set villager data from Java metadata
    ///
    /// Based on Java's setVillagerData(EntityMetadata<VillagerData>).
    pub fn set_villager_data(&self, java_profession: i32, java_region: i32, java_level: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Convert profession
        let bedrock_profession = Self::java_profession_to_bedrock(java_profession);
        self.profession.store(bedrock_profession, Ordering::Relaxed);
        self.merchant.mob().base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(bedrock_profession),
        );

        // Can trade if not nitwit (14) and not none (0)
        let can_trade = bedrock_profession != 14 && bedrock_profession != 0;
        self.can_trade_with.store(can_trade, Ordering::Relaxed);

        // Convert region
        let bedrock_region = Self::java_region_to_bedrock(java_region);
        self.region.store(bedrock_region, Ordering::Relaxed);
        self.merchant.mob().base().set_entity_data(
            ENTITY_DATA_MARK_VARIANT,
            EntityDataValue::Int(bedrock_region),
        );

        // Trade tier (Bedrock is 0-indexed, Java is 1-indexed)
        let bedrock_tier = java_level - 1;
        self.trade_tier.store(bedrock_tier, Ordering::Relaxed);
        self.merchant.mob().base().set_entity_data(
            ENTITY_DATA_TRADE_TIER,
            EntityDataValue::Int(bedrock_tier),
        );
    }

    /// Convert Java profession ID to Bedrock
    pub fn java_profession_to_bedrock(java_profession: i32) -> i32 {
        if java_profession >= 0 && (java_profession as usize) < VILLAGER_PROFESSIONS.len() {
            VILLAGER_PROFESSIONS[java_profession as usize]
        } else {
            0 // Default to NONE
        }
    }

    /// Convert Java region ID to Bedrock
    pub fn java_region_to_bedrock(java_region: i32) -> i32 {
        if java_region >= 0 && (java_region as usize) < VILLAGER_REGIONS.len() {
            VILLAGER_REGIONS[java_region as usize]
        } else {
            0 // Default to PLAINS
        }
    }

    /// Get current profession (Bedrock ID)
    pub fn profession(&self) -> i32 {
        self.profession.load(Ordering::Relaxed)
    }

    /// Get current region (Bedrock ID)
    pub fn region(&self) -> i32 {
        self.region.load(Ordering::Relaxed)
    }

    /// Get current trade tier (0-indexed)
    pub fn trade_tier(&self) -> i32 {
        self.trade_tier.load(Ordering::Relaxed)
    }

    /// Check if this villager can trade
    pub fn can_trade_with(&self) -> bool {
        self.can_trade_with.load(Ordering::Relaxed)
    }

    /// Set sleeping state
    pub fn set_sleeping(&self, sleeping: bool) {
        self.merchant.mob().base().set_flag(EntityFlag::Sleeping, sleeping);
    }

    /// Check if sleeping
    pub fn is_sleeping(&self) -> bool {
        self.merchant.mob().base().get_flag(EntityFlag::Sleeping)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.merchant.mob().base().build_entity_data()
    }
}

impl Leashable for VillagerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.merchant.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.merchant.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false // Villagers cannot be leashed
    }
}

impl Entity for VillagerEntity {
    fn base(&self) -> &EntityBase {
        self.merchant.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:villager_v2"
    }
}

/// Wandering trader entity
///
/// Wandering traders are special merchants that appear randomly.
pub struct WanderingTraderEntity {
    /// The merchant entity this trader wraps
    merchant: AbstractMerchantEntity,
}

impl WanderingTraderEntity {
    /// Create a new wandering trader entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            merchant: AbstractMerchantEntity::new(geyser_id, "minecraft:wandering_trader"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            merchant: AbstractMerchantEntity::with_position(geyser_id, "minecraft:wandering_trader", position),
        }
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.merchant.mob().base().build_entity_data()
    }
}

impl Leashable for WanderingTraderEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.merchant.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.merchant.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for WanderingTraderEntity {
    fn base(&self) -> &EntityBase {
        self.merchant.mob().base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:wandering_trader"
    }
}

/// Allay entity
///
/// Allays are flying mobs that collect items and can duplicate when given amethyst.
pub struct AllayEntity {
    /// The mob entity this allay wraps
    mob: MobEntity,
    /// Whether this allay can duplicate
    can_duplicate: AtomicBool,
}

impl AllayEntity {
    /// Create a new allay entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            mob: MobEntity::new(geyser_id, "minecraft:allay"),
            can_duplicate: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            mob: MobEntity::with_position(geyser_id, "minecraft:allay", position),
            can_duplicate: AtomicBool::new(false),
        }
    }

    /// Set dancing state
    ///
    /// Based on Java's setDancing(BooleanEntityMetadata).
    pub fn set_dancing(&self, dancing: bool) {
        self.mob.base().set_flag(EntityFlag::Dancing, dancing);
    }

    /// Check if dancing
    pub fn is_dancing(&self) -> bool {
        self.mob.base().get_flag(EntityFlag::Dancing)
    }

    /// Set can duplicate state
    ///
    /// Based on Java's setCanDuplicate(BooleanEntityMetadata).
    pub fn set_can_duplicate(&self, can_duplicate: bool) {
        self.can_duplicate.store(can_duplicate, Ordering::Relaxed);
    }

    /// Check if can duplicate
    pub fn can_duplicate(&self) -> bool {
        self.can_duplicate.load(Ordering::Relaxed)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.mob.base().build_entity_data()
    }
}

impl Leashable for AllayEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.mob.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.mob.leash_holder_bedrock_id()
    }
}

impl Entity for AllayEntity {
    fn base(&self) -> &EntityBase {
        self.mob.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:allay"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_abstract_merchant_creation() {
        let merchant = AbstractMerchantEntity::new(123, "minecraft:villager_v2");
        assert_eq!(merchant.geyser_id(), 123);
    }

    #[test]
    fn test_abstract_merchant_cannot_be_leashed() {
        let merchant = AbstractMerchantEntity::new(1, "minecraft:villager_v2");
        assert!(!merchant.can_be_leashed());
    }

    #[test]
    fn test_villager_creation() {
        let villager = VillagerEntity::new(123);
        assert_eq!(villager.geyser_id(), 123);
        assert_eq!(villager.bedrock_entity_type(), "minecraft:villager_v2");
    }

    #[test]
    fn test_villager_data() {
        let villager = VillagerEntity::new(1);

        // Set to farmer (profession 5 in Java -> 1 in Bedrock), plains (2 -> 0), level 2 (-> 1)
        villager.set_villager_data(5, 2, 2);

        assert_eq!(villager.profession(), 1); // FARMER
        assert_eq!(villager.region(), 0);     // PLAINS
        assert_eq!(villager.trade_tier(), 1); // Level 2 -> tier 1
        assert!(villager.can_trade_with());
    }

    #[test]
    fn test_villager_nitwit_cannot_trade() {
        let villager = VillagerEntity::new(1);

        // Nitwit profession (11 in Java -> 14 in Bedrock)
        villager.set_villager_data(11, 0, 1);

        assert_eq!(villager.profession(), 14); // NITWIT
        assert!(!villager.can_trade_with());
    }

    #[test]
    fn test_villager_none_profession_cannot_trade() {
        let villager = VillagerEntity::new(1);

        // None profession (0 in Java -> 0 in Bedrock)
        villager.set_villager_data(0, 0, 1);

        assert_eq!(villager.profession(), 0); // NONE
        assert!(!villager.can_trade_with());
    }

    #[test]
    fn test_villager_sleeping() {
        let villager = VillagerEntity::new(1);
        assert!(!villager.is_sleeping());

        villager.set_sleeping(true);
        assert!(villager.is_sleeping());
    }

    #[test]
    fn test_villager_profession_mapping() {
        // Test a few key mappings
        assert_eq!(VillagerEntity::java_profession_to_bedrock(0), 0);  // NONE
        assert_eq!(VillagerEntity::java_profession_to_bedrock(5), 1);  // FARMER
        assert_eq!(VillagerEntity::java_profession_to_bedrock(11), 14); // NITWIT
        assert_eq!(VillagerEntity::java_profession_to_bedrock(99), 0); // Invalid -> NONE
    }

    #[test]
    fn test_villager_region_mapping() {
        assert_eq!(VillagerEntity::java_region_to_bedrock(0), 1); // DESERT
        assert_eq!(VillagerEntity::java_region_to_bedrock(2), 0); // PLAINS
        assert_eq!(VillagerEntity::java_region_to_bedrock(6), 6); // TAIGA
        assert_eq!(VillagerEntity::java_region_to_bedrock(99), 0); // Invalid -> PLAINS
    }

    #[test]
    fn test_wandering_trader_creation() {
        let trader = WanderingTraderEntity::new(123);
        assert_eq!(trader.geyser_id(), 123);
        assert_eq!(trader.bedrock_entity_type(), "minecraft:wandering_trader");
        assert!(!trader.can_be_leashed());
    }

    #[test]
    fn test_allay_creation() {
        let allay = AllayEntity::new(123);
        assert_eq!(allay.geyser_id(), 123);
        assert_eq!(allay.bedrock_entity_type(), "minecraft:allay");
    }

    #[test]
    fn test_allay_dancing() {
        let allay = AllayEntity::new(1);
        assert!(!allay.is_dancing());

        allay.set_dancing(true);
        assert!(allay.is_dancing());
        assert!(allay.base().get_flag(EntityFlag::Dancing));
    }

    #[test]
    fn test_allay_duplicate() {
        let allay = AllayEntity::new(1);
        assert!(!allay.can_duplicate());

        allay.set_can_duplicate(true);
        assert!(allay.can_duplicate());
    }
}
