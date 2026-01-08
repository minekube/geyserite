//! Golem entities - constructed utility mobs
//!
//! Ported from: org/geysermc/geyser/entity/type/living/GolemEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/GolemEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/IronGolemEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/IronGolemEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/SnowGolemEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/SnowGolemEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/CopperGolemEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/CopperGolemEntity.java
//!
//! Golems are player-created utility mobs that defend villages.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::CreatureEntity;

/// Entity data type ID for color 2
const ENTITY_DATA_COLOR_2: u32 = 4; // EntityDataTypes.COLOR_2

/// Golem entity base class
///
/// Golems are utility mobs that can be created by players.
pub struct GolemEntity {
    /// The creature entity this golem wraps
    creature: CreatureEntity,
}

impl GolemEntity {
    /// Create a new golem entity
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

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.creature.base().build_entity_data()
    }
}

impl Leashable for GolemEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.creature.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.creature.leash_holder_bedrock_id()
    }
}

impl Entity for GolemEntity {
    fn base(&self) -> &EntityBase {
        self.creature.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.creature.bedrock_entity_type()
    }
}

/// Iron golem entity
///
/// Iron golems are large defensive mobs that protect villages.
/// They show cracks when damaged and can be healed with iron ingots.
pub struct IronGolemEntity {
    /// Base golem entity
    golem: GolemEntity,
}

impl IronGolemEntity {
    /// Create a new iron golem entity
    pub fn new(geyser_id: u64) -> Self {
        let mut entity = Self {
            golem: GolemEntity::new(geyser_id, "minecraft:iron_golem"),
        };
        entity.init_iron_golem();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        let mut entity = Self {
            golem: GolemEntity::with_position(geyser_id, "minecraft:iron_golem", position),
        };
        entity.init_iron_golem();
        entity
    }

    /// Initialize iron golem specific settings
    fn init_iron_golem(&mut self) {
        use bedrock_protocol_rs::types::EntityDataValue;

        // Indicate that we should show cracks through a resource pack
        self.golem.creature.base().set_flag(EntityFlag::Bribed, true);
        // Required, or else the overlay is black
        self.golem.creature.base().set_entity_data(
            ENTITY_DATA_COLOR_2,
            EntityDataValue::Byte(0),
        );
        // Default max health - ensures correct cracked texture
        // Note: max_health is stored in LivingEntity, which is tracked at a higher level
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.golem.build_entity_data()
    }
}

impl Leashable for IronGolemEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.golem.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.golem.leash_holder_bedrock_id()
    }
}

impl Entity for IronGolemEntity {
    fn base(&self) -> &EntityBase {
        self.golem.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:iron_golem"
    }
}

/// Snow golem entity
///
/// Snow golems are utility mobs that throw snowballs at enemies.
/// They can be sheared to remove their pumpkin head.
pub struct SnowGolemEntity {
    /// Base golem entity
    golem: GolemEntity,
}

impl SnowGolemEntity {
    /// Create a new snow golem entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            golem: GolemEntity::new(geyser_id, "minecraft:snow_golem"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            golem: GolemEntity::with_position(geyser_id, "minecraft:snow_golem", position),
        }
    }

    /// Set snow golem flags from Java metadata
    ///
    /// Based on Java's setSnowGolemFlags(ByteEntityMetadata).
    /// Bit 4: Has pumpkin (inverted for sheared flag)
    pub fn set_snow_golem_flags(&self, flags: u8) {
        // Handle the visibility of the pumpkin
        // If bit 4 is NOT set, the golem has been sheared (no pumpkin)
        let sheared = (flags & 0x10) != 0x10;
        self.golem.creature.base().set_flag(EntityFlag::Sheared, sheared);
    }

    /// Check if the snow golem has been sheared (no pumpkin)
    pub fn is_sheared(&self) -> bool {
        self.golem.creature.base().get_flag(EntityFlag::Sheared)
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.golem.build_entity_data()
    }
}

impl Leashable for SnowGolemEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.golem.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.golem.leash_holder_bedrock_id()
    }
}

impl Entity for SnowGolemEntity {
    fn base(&self) -> &EntityBase {
        self.golem.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:snow_golem"
    }
}

/// Copper golem oxidation level
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OxidationLevel {
    #[default]
    Unoxidized,
    Exposed,
    Weathered,
    Oxidized,
}

/// Copper golem chest interaction state
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChestInteractionState {
    #[default]
    None,
    Take,
    TakeFail,
    Put,
    PutFail,
}

/// Copper golem entity
///
/// Copper golems are utility mobs that oxidize over time.
pub struct CopperGolemEntity {
    /// Base golem entity
    golem: GolemEntity,
    /// Whether the golem has a flower
    has_flower: std::sync::atomic::AtomicBool,
    /// Current oxidation level
    oxidation_level: parking_lot::RwLock<OxidationLevel>,
    /// Current chest interaction state
    chest_interaction: parking_lot::RwLock<ChestInteractionState>,
}

impl CopperGolemEntity {
    /// Create a new copper golem entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            golem: GolemEntity::new(geyser_id, "minecraft:copper_golem"),
            has_flower: std::sync::atomic::AtomicBool::new(false),
            oxidation_level: parking_lot::RwLock::new(OxidationLevel::default()),
            chest_interaction: parking_lot::RwLock::new(ChestInteractionState::default()),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            golem: GolemEntity::with_position(geyser_id, "minecraft:copper_golem", position),
            has_flower: std::sync::atomic::AtomicBool::new(false),
            oxidation_level: parking_lot::RwLock::new(OxidationLevel::default()),
            chest_interaction: parking_lot::RwLock::new(ChestInteractionState::default()),
        }
    }

    /// Set whether the copper golem has a flower
    pub fn set_has_flower(&self, has_flower: bool) {
        self.has_flower.store(has_flower, std::sync::atomic::Ordering::Relaxed);
    }

    /// Check if the copper golem has a flower
    pub fn has_flower(&self) -> bool {
        self.has_flower.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Set the oxidation level
    pub fn set_oxidation_level(&self, level: OxidationLevel) {
        *self.oxidation_level.write() = level;
    }

    /// Get the oxidation level
    pub fn oxidation_level(&self) -> OxidationLevel {
        *self.oxidation_level.read()
    }

    /// Set the chest interaction state
    pub fn set_chest_interaction(&self, state: ChestInteractionState) {
        *self.chest_interaction.write() = state;
    }

    /// Get the chest interaction state
    pub fn chest_interaction(&self) -> ChestInteractionState {
        *self.chest_interaction.read()
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.golem.build_entity_data()
    }
}

impl Leashable for CopperGolemEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.golem.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.golem.leash_holder_bedrock_id()
    }
}

impl Entity for CopperGolemEntity {
    fn base(&self) -> &EntityBase {
        self.golem.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:copper_golem"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_golem_creation() {
        let golem = GolemEntity::new(123, "minecraft:iron_golem");
        assert_eq!(golem.geyser_id(), 123);
    }

    #[test]
    fn test_iron_golem_creation() {
        let golem = IronGolemEntity::new(456);
        assert_eq!(golem.geyser_id(), 456);
        assert_eq!(golem.bedrock_entity_type(), "minecraft:iron_golem");
        // Check that bribed flag is set (for crack overlay)
        assert!(golem.golem.creature.base().get_flag(EntityFlag::Bribed));
    }

    #[test]
    fn test_snow_golem_creation() {
        let golem = SnowGolemEntity::new(789);
        assert_eq!(golem.geyser_id(), 789);
        assert_eq!(golem.bedrock_entity_type(), "minecraft:snow_golem");
        assert!(!golem.is_sheared());
    }

    #[test]
    fn test_snow_golem_shearing() {
        let golem = SnowGolemEntity::new(1);

        // With pumpkin (bit 4 set)
        golem.set_snow_golem_flags(0x10);
        assert!(!golem.is_sheared());

        // Without pumpkin (bit 4 not set)
        golem.set_snow_golem_flags(0x00);
        assert!(golem.is_sheared());
    }

    #[test]
    fn test_copper_golem_creation() {
        let golem = CopperGolemEntity::new(111);
        assert_eq!(golem.geyser_id(), 111);
        assert_eq!(golem.bedrock_entity_type(), "minecraft:copper_golem");
        assert!(!golem.has_flower());
        assert_eq!(golem.oxidation_level(), OxidationLevel::Unoxidized);
    }

    #[test]
    fn test_copper_golem_oxidation() {
        let golem = CopperGolemEntity::new(1);

        golem.set_oxidation_level(OxidationLevel::Exposed);
        assert_eq!(golem.oxidation_level(), OxidationLevel::Exposed);

        golem.set_oxidation_level(OxidationLevel::Oxidized);
        assert_eq!(golem.oxidation_level(), OxidationLevel::Oxidized);
    }

    #[test]
    fn test_golem_with_position() {
        let pos = Vec3f::new(100.0, 64.0, -50.0);
        let golem = IronGolemEntity::with_position(333, pos);
        assert_eq!(golem.position().x, 100.0);
        assert_eq!(golem.position().y, 64.0);
        assert_eq!(golem.position().z, -50.0);
    }
}
