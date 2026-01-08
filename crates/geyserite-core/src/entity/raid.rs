//! Raid participant entities - illagers and ravagers
//!
//! Ported from:
//! - org/geysermc/geyser/entity/type/living/monster/raid/RaidParticipantEntity.java
//! - org/geysermc/geyser/entity/type/living/monster/raid/AbstractIllagerEntity.java
//! - org/geysermc/geyser/entity/type/living/monster/raid/SpellcasterIllagerEntity.java
//! - org/geysermc/geyser/entity/type/living/monster/raid/VindicatorEntity.java
//! - org/geysermc/geyser/entity/type/living/monster/raid/PillagerEntity.java
//! - org/geysermc/geyser/entity/type/living/monster/raid/RavagerEntity.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/entity/type/living/monster/raid

use std::sync::atomic::{AtomicBool, Ordering};

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::MonsterEntity;

/// Entity data type ID for target entity ID
const ENTITY_DATA_TARGET_EID: u32 = 5; // EntityDataTypes.TARGET_EID

/// Entity data type ID for charge amount (crossbow)
const ENTITY_DATA_CHARGE_AMOUNT: u32 = 79; // EntityDataTypes.CHARGE_AMOUNT

/// Entity data type ID for evoker spell casting color
const ENTITY_DATA_EVOKER_SPELL_CASTING_COLOR: u32 = 76; // EntityDataTypes.EVOKER_SPELL_CASTING_COLOR

/// Particle color for summoning vex
const SUMMON_VEX_PARTICLE_COLOR: i32 = (179 << 16) | (179 << 8) | 204;

/// Particle color for attack spell
const ATTACK_PARTICLE_COLOR: i32 = (102 << 16) | (77 << 8) | 89;

/// Particle color for wololo spell
const WOLOLO_PARTICLE_COLOR: i32 = (179 << 16) | (128 << 8) | 51;

/// Raid participant entity
///
/// Base class for all entities that can participate in raids.
pub struct RaidParticipantEntity {
    /// The monster entity this raid participant wraps
    pub monster: MonsterEntity,
}

impl RaidParticipantEntity {
    /// Create a new raid participant entity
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
}

impl Leashable for RaidParticipantEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for RaidParticipantEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.monster.bedrock_entity_type()
    }
}

/// Abstract illager entity
///
/// Base class for illager mobs (pillagers, vindicators, evokers, etc.)
pub struct AbstractIllagerEntity {
    /// The raid participant entity this illager wraps
    pub raid_participant: RaidParticipantEntity,
}

impl AbstractIllagerEntity {
    /// Create a new abstract illager entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        Self {
            raid_participant: RaidParticipantEntity::new(geyser_id, entity_type),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        Self {
            raid_participant: RaidParticipantEntity::with_position(geyser_id, entity_type, position),
        }
    }
}

impl Leashable for AbstractIllagerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.raid_participant.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.raid_participant.leash_holder_bedrock_id()
    }
}

impl Entity for AbstractIllagerEntity {
    fn base(&self) -> &EntityBase {
        self.raid_participant.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.raid_participant.bedrock_entity_type()
    }
}

/// Spellcaster illager entity
///
/// Base class for illagers that cast spells (evokers, illusioners).
pub struct SpellcasterIllagerEntity {
    /// The abstract illager entity this spellcaster wraps
    illager: AbstractIllagerEntity,
    /// Whether this is an illusioner (for optional pack support)
    is_illusioner: bool,
}

impl SpellcasterIllagerEntity {
    /// Create a new spellcaster illager entity
    pub fn new(geyser_id: u64, entity_type: &'static str, is_illusioner: bool) -> Self {
        let mut entity = Self {
            illager: AbstractIllagerEntity::new(geyser_id, entity_type),
            is_illusioner,
        };
        entity.init_spellcaster();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, is_illusioner: bool, position: Vec3f) -> Self {
        let mut entity = Self {
            illager: AbstractIllagerEntity::with_position(geyser_id, entity_type, position),
            is_illusioner,
        };
        entity.init_spellcaster();
        entity
    }

    /// Initialize spellcaster metadata
    fn init_spellcaster(&mut self) {
        // OptionalPack usage - bribed flag for illusioner support
        if self.is_illusioner {
            self.illager.raid_participant.monster.base().set_flag(EntityFlag::Bribed, true);
        }
    }

    /// Set spell type from Java metadata
    ///
    /// Based on Java's setSpellType(ByteEntityMetadata).
    pub fn set_spell_type(&self, spell_type: u8) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Summon vex, attack, or wololo
        let casting = spell_type == 1 || spell_type == 2 || spell_type == 3;
        self.illager.raid_participant.monster.base().set_flag(EntityFlag::Casting, casting);

        // Set the spell color based on Java values
        let rgb_data = match spell_type {
            1 => SUMMON_VEX_PARTICLE_COLOR,
            2 => ATTACK_PARTICLE_COLOR,
            3 => WOLOLO_PARTICLE_COLOR,
            _ => 0,
        };

        self.illager.raid_participant.monster.base().set_entity_data(
            ENTITY_DATA_EVOKER_SPELL_CASTING_COLOR,
            EntityDataValue::Int(rgb_data),
        );
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.illager.raid_participant.monster.base().build_entity_data()
    }
}

impl Leashable for SpellcasterIllagerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.illager.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.illager.leash_holder_bedrock_id()
    }
}

impl Entity for SpellcasterIllagerEntity {
    fn base(&self) -> &EntityBase {
        self.illager.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.illager.bedrock_entity_type()
    }
}

/// Evoker entity
pub struct EvokerEntity {
    spellcaster: SpellcasterIllagerEntity,
}

impl EvokerEntity {
    /// Create a new evoker entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            spellcaster: SpellcasterIllagerEntity::new(geyser_id, "minecraft:evocation_illager", false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            spellcaster: SpellcasterIllagerEntity::with_position(geyser_id, "minecraft:evocation_illager", false, position),
        }
    }

    /// Set spell type
    pub fn set_spell_type(&self, spell_type: u8) {
        self.spellcaster.set_spell_type(spell_type);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.spellcaster.build_entity_data()
    }
}

impl Leashable for EvokerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.spellcaster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.spellcaster.leash_holder_bedrock_id()
    }
}

impl Entity for EvokerEntity {
    fn base(&self) -> &EntityBase {
        self.spellcaster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:evocation_illager"
    }
}

/// Illusioner entity
pub struct IllusionerEntity {
    spellcaster: SpellcasterIllagerEntity,
}

impl IllusionerEntity {
    /// Create a new illusioner entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            spellcaster: SpellcasterIllagerEntity::new(geyser_id, "minecraft:evocation_illager", true),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            spellcaster: SpellcasterIllagerEntity::with_position(geyser_id, "minecraft:evocation_illager", true, position),
        }
    }

    /// Set spell type
    pub fn set_spell_type(&self, spell_type: u8) {
        self.spellcaster.set_spell_type(spell_type);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.spellcaster.build_entity_data()
    }
}

impl Leashable for IllusionerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.spellcaster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.spellcaster.leash_holder_bedrock_id()
    }
}

impl Entity for IllusionerEntity {
    fn base(&self) -> &EntityBase {
        self.spellcaster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        // Uses evoker model with bribed flag for optional pack
        "minecraft:evocation_illager"
    }
}

/// Vindicator entity
///
/// Vindicators are axe-wielding illagers.
pub struct VindicatorEntity {
    /// The abstract illager entity this vindicator wraps
    illager: AbstractIllagerEntity,
}

impl VindicatorEntity {
    /// Create a new vindicator entity
    pub fn new(geyser_id: u64, player_geyser_id: u64) -> Self {
        let mut entity = Self {
            illager: AbstractIllagerEntity::new(geyser_id, "minecraft:vindicator"),
        };
        entity.init_vindicator(player_geyser_id);
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, player_geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            illager: AbstractIllagerEntity::with_position(geyser_id, "minecraft:vindicator", position),
        };
        entity.init_vindicator(player_geyser_id);
        entity
    }

    /// Initialize vindicator metadata
    fn init_vindicator(&mut self, player_geyser_id: u64) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Set target to player for attack animation
        self.illager.raid_participant.monster.base().set_entity_data(
            ENTITY_DATA_TARGET_EID,
            EntityDataValue::Long(player_geyser_id as i64),
        );
    }

    /// Set mob flags from Java metadata
    ///
    /// Based on Java's setMobFlags(ByteEntityMetadata).
    pub fn set_mob_flags(&self, flags: u8) {
        // Allow the axe to be shown if necessary
        let angry = (flags & 0x04) == 0x04;
        self.illager.raid_participant.monster.base().set_flag(EntityFlag::Angry, angry);
    }

    /// Whether this entity uses arm swing attack animation
    pub fn use_arm_swing_attack(&self) -> bool {
        true
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.illager.raid_participant.monster.base().build_entity_data()
    }
}

impl Leashable for VindicatorEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.illager.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.illager.leash_holder_bedrock_id()
    }
}

impl Entity for VindicatorEntity {
    fn base(&self) -> &EntityBase {
        self.illager.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:vindicator"
    }
}

/// Pillager entity
///
/// Pillagers are crossbow-wielding illagers.
pub struct PillagerEntity {
    /// The abstract illager entity this pillager wraps
    illager: AbstractIllagerEntity,
    /// Whether currently charging crossbow
    is_charging: AtomicBool,
    /// Whether crossbow is charged
    is_charged: AtomicBool,
}

impl PillagerEntity {
    /// Create a new pillager entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            illager: AbstractIllagerEntity::new(geyser_id, "minecraft:pillager"),
            is_charging: AtomicBool::new(false),
            is_charged: AtomicBool::new(false),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            illager: AbstractIllagerEntity::with_position(geyser_id, "minecraft:pillager", position),
            is_charging: AtomicBool::new(false),
            is_charged: AtomicBool::new(false),
        }
    }

    /// Set charging crossbow state
    ///
    /// Based on Java's setChargingCrossbow(BooleanEntityMetadata).
    pub fn set_charging_crossbow(&self, charging: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.is_charging.store(charging, Ordering::Relaxed);
        self.illager.raid_participant.monster.base().set_flag(EntityFlag::Charging, charging);

        let charge_amount: i8 = if charging { 64 } else { 0 };
        self.illager.raid_participant.monster.base().set_entity_data(
            ENTITY_DATA_CHARGE_AMOUNT,
            EntityDataValue::Byte(charge_amount),
        );
    }

    /// Check if charging crossbow
    pub fn is_charging_crossbow(&self) -> bool {
        self.is_charging.load(Ordering::Relaxed)
    }

    /// Set crossbow as fully charged
    pub fn set_crossbow_charged(&self, charged: bool) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.is_charged.store(charged, Ordering::Relaxed);
        self.illager.raid_participant.monster.base().set_flag(EntityFlag::Charged, charged);
        self.illager.raid_participant.monster.base().set_flag(EntityFlag::UsingItem, charged);

        let charge_amount: i8 = if charged { i8::MAX } else { 0 };
        self.illager.raid_participant.monster.base().set_entity_data(
            ENTITY_DATA_CHARGE_AMOUNT,
            EntityDataValue::Byte(charge_amount),
        );

        if charged {
            self.illager.raid_participant.monster.base().set_flag(EntityFlag::Charging, false);
        }
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.illager.raid_participant.monster.base().build_entity_data()
    }
}

impl Leashable for PillagerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.illager.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.illager.leash_holder_bedrock_id()
    }
}

impl Entity for PillagerEntity {
    fn base(&self) -> &EntityBase {
        self.illager.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:pillager"
    }
}

/// Ravager entity
///
/// Ravagers are large beast mobs used by illagers.
pub struct RavagerEntity {
    /// The raid participant entity this ravager wraps
    raid_participant: RaidParticipantEntity,
}

impl RavagerEntity {
    /// Create a new ravager entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            raid_participant: RaidParticipantEntity::new(geyser_id, "minecraft:ravager"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            raid_participant: RaidParticipantEntity::with_position(geyser_id, "minecraft:ravager", position),
        }
    }

    /// Handle arm swing attack animation
    ///
    /// Based on Java's useArmSwingAttack().
    /// Returns true to indicate this entity uses arm swing attack.
    /// Note: The delayed attack animation requires scheduling which is handled at translator level.
    pub fn use_arm_swing_attack(&self) -> bool {
        // Set delayed attack false then true after 75ms
        // This is handled at the translator/session level since we need async scheduling
        true
    }

    /// Set delayed attack flag for attack animation
    pub fn set_delayed_attack(&self, delayed: bool) {
        self.raid_participant.monster.base().set_flag(EntityFlag::DelayedAttack, delayed);
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.raid_participant.monster.base().build_entity_data()
    }
}

impl Leashable for RavagerEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.raid_participant.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.raid_participant.leash_holder_bedrock_id()
    }
}

impl Entity for RavagerEntity {
    fn base(&self) -> &EntityBase {
        self.raid_participant.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:ravager"
    }
}

/// Witch entity (not a raid entity, but related)
pub struct WitchEntity {
    monster: MonsterEntity,
}

impl WitchEntity {
    /// Create a new witch entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            monster: MonsterEntity::new(geyser_id, "minecraft:witch"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            monster: MonsterEntity::with_position(geyser_id, "minecraft:witch", position),
        }
    }

    /// Set whether the witch is using an item (drinking potion)
    ///
    /// Based on Java's setUsingItem - witches show drinking animation via UsingItem flag.
    pub fn set_using_item(&self, using: bool) {
        self.monster.base().set_flag(EntityFlag::UsingItem, using);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.monster.base().build_entity_data()
    }
}

impl Leashable for WitchEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.monster.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.monster.leash_holder_bedrock_id()
    }
}

impl Entity for WitchEntity {
    fn base(&self) -> &EntityBase {
        self.monster.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:witch"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bedrock_protocol_rs::types::EntityDataValue;

    #[test]
    fn test_vindicator_creation() {
        let vindicator = VindicatorEntity::new(123, 1);
        assert_eq!(vindicator.geyser_id(), 123);
        assert_eq!(vindicator.bedrock_entity_type(), "minecraft:vindicator");
        assert!(vindicator.use_arm_swing_attack());
    }

    #[test]
    fn test_vindicator_angry() {
        let vindicator = VindicatorEntity::new(1, 999);

        vindicator.set_mob_flags(0x04);
        assert!(vindicator.illager.raid_participant.monster.base().get_flag(EntityFlag::Angry));

        vindicator.set_mob_flags(0x00);
        assert!(!vindicator.illager.raid_participant.monster.base().get_flag(EntityFlag::Angry));
    }

    #[test]
    fn test_pillager_crossbow() {
        let pillager = PillagerEntity::new(1);

        // Test charging
        pillager.set_charging_crossbow(true);
        assert!(pillager.is_charging_crossbow());
        let data = pillager.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_CHARGE_AMOUNT),
            Some(EntityDataValue::Byte(64))
        ));

        // Test charged
        pillager.set_crossbow_charged(true);
        let data = pillager.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_CHARGE_AMOUNT),
            Some(EntityDataValue::Byte(127))
        ));
    }

    #[test]
    fn test_evoker_spells() {
        let evoker = EvokerEntity::new(1);

        // Test summon vex spell
        evoker.set_spell_type(1);
        let data = evoker.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_EVOKER_SPELL_CASTING_COLOR),
            Some(EntityDataValue::Int(color)) if *color == SUMMON_VEX_PARTICLE_COLOR
        ));

        // Test attack spell
        evoker.set_spell_type(2);
        let data = evoker.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_EVOKER_SPELL_CASTING_COLOR),
            Some(EntityDataValue::Int(color)) if *color == ATTACK_PARTICLE_COLOR
        ));
    }

    #[test]
    fn test_illusioner_bribed() {
        let illusioner = IllusionerEntity::new(1);
        assert!(illusioner.spellcaster.illager.raid_participant.monster.base().get_flag(EntityFlag::Bribed));
    }

    #[test]
    fn test_ravager_creation() {
        let ravager = RavagerEntity::new(123);
        assert_eq!(ravager.geyser_id(), 123);
        assert_eq!(ravager.bedrock_entity_type(), "minecraft:ravager");
        assert!(ravager.use_arm_swing_attack());
    }

    #[test]
    fn test_ravager_delayed_attack() {
        let ravager = RavagerEntity::new(1);
        ravager.set_delayed_attack(true);
        assert!(ravager.raid_participant.monster.base().get_flag(EntityFlag::DelayedAttack));
    }

    #[test]
    fn test_witch_creation() {
        let witch = WitchEntity::new(123);
        assert_eq!(witch.geyser_id(), 123);
        assert_eq!(witch.bedrock_entity_type(), "minecraft:witch");
    }

    #[test]
    fn test_witch_using_item() {
        let witch = WitchEntity::new(1);
        witch.set_using_item(true);
        assert!(witch.monster.base().get_flag(EntityFlag::UsingItem));
    }
}
