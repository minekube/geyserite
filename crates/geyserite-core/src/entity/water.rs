//! Water entities - aquatic mobs
//!
//! Ported from: org/geysermc/geyser/entity/type/living/WaterEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/WaterEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/AbstractFishEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/AbstractFishEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/TropicalFishEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/TropicalFishEntity.java
//!
//! Ported from: org/geysermc/geyser/entity/type/living/animal/PufferFishEntity.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/entity/type/living/animal/PufferFishEntity.java
//!
//! Water entities are aquatic mobs that cannot be leashed.

use super::base::{Entity, EntityBase, EntityFlag, Vec3f};
use super::mob::Leashable;
use super::monster::CreatureEntity;

/// Entity data type ID for variant
const ENTITY_DATA_VARIANT: u32 = 2; // EntityDataTypes.VARIANT

/// Entity data type ID for mark variant
const ENTITY_DATA_MARK_VARIANT: u32 = 26; // EntityDataTypes.MARK_VARIANT

/// Entity data type ID for color
const ENTITY_DATA_COLOR: u32 = 3; // EntityDataTypes.COLOR

/// Entity data type ID for color 2
const ENTITY_DATA_COLOR_2: u32 = 4; // EntityDataTypes.COLOR_2

/// Entity data type ID for puffed state
const ENTITY_DATA_PUFFED_STATE: u32 = 122; // EntityDataTypes.PUFFED_STATE

/// Water entity base class
///
/// Water entities are aquatic mobs that cannot be leashed.
pub struct WaterEntity {
    /// The creature entity this water entity wraps
    creature: CreatureEntity,
}

impl WaterEntity {
    /// Create a new water entity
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
}

impl Leashable for WaterEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.creature.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.creature.leash_holder_bedrock_id()
    }

    /// Water entities cannot be leashed
    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for WaterEntity {
    fn base(&self) -> &EntityBase {
        self.creature.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.creature.bedrock_entity_type()
    }
}

/// Abstract fish entity base class
///
/// Fish are small aquatic mobs that can be bucketed.
pub struct AbstractFishEntity {
    /// The water entity this fish wraps
    water: WaterEntity,
}

impl AbstractFishEntity {
    /// Create a new abstract fish entity
    pub fn new(geyser_id: u64, entity_type: &'static str) -> Self {
        let mut entity = Self {
            water: WaterEntity::new(geyser_id, entity_type),
        };
        entity.init_fish_flags();
        entity
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, entity_type: &'static str, position: Vec3f) -> Self {
        let mut entity = Self {
            water: WaterEntity::with_position(geyser_id, entity_type, position),
        };
        entity.init_fish_flags();
        entity
    }

    /// Initialize fish-specific flags
    fn init_fish_flags(&mut self) {
        self.water.creature.base().set_flag(EntityFlag::CanSwim, true);
        self.water.creature.base().set_flag(EntityFlag::Breathing, true);
        self.water.creature.base().set_flag(EntityFlag::CanClimb, false);
        self.water.creature.base().set_flag(EntityFlag::HasGravity, false);
    }

    /// Get the water entity base
    pub fn water(&self) -> &WaterEntity {
        &self.water
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.water.creature.base().build_entity_data()
    }
}

impl Leashable for AbstractFishEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.water.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.water.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for AbstractFishEntity {
    fn base(&self) -> &EntityBase {
        self.water.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        self.water.bedrock_entity_type()
    }
}

/// Tropical fish entity
///
/// Tropical fish come in many color and pattern variants.
pub struct TropicalFishEntity {
    /// Base fish entity
    fish: AbstractFishEntity,
}

impl TropicalFishEntity {
    /// Predefined variant numbers that get special names
    pub const PREDEFINED_VARIANTS: &'static [i32] = &[
        117506305, 117899265, 185008129, 117441793, 118161664, 65536, 50726144, 67764993,
        234882305, 67110144, 117441025, 16778497, 101253888, 50660352, 918529, 235340288,
        918273, 67108865, 917504, 459008, 67699456, 67371009,
    ];

    /// Variant names (indexed by 6*shape + pattern)
    pub const VARIANT_NAMES: &'static [&'static str] = &[
        "kob", "sunstreak", "snooper", "dasher", "brinely", "spotty",
        "flopper", "stripey", "glitter", "blockfish", "betty", "clayfish",
    ];

    /// Color names for dye colors 0-15
    pub const COLOR_NAMES: &'static [&'static str] = &[
        "white", "orange", "magenta", "light_blue", "yellow", "lime",
        "pink", "gray", "light_gray", "cyan", "purple", "blue",
        "brown", "green", "red", "black",
    ];

    /// Create a new tropical fish entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            fish: AbstractFishEntity::new(geyser_id, "minecraft:tropicalfish"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            fish: AbstractFishEntity::with_position(geyser_id, "minecraft:tropicalfish", position),
        }
    }

    /// Set fish variant from Java metadata
    ///
    /// Based on Java's setFishVariant(IntEntityMetadata).
    pub fn set_fish_variant(&self, var_number: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        let shape = Self::get_shape(var_number);
        let pattern = Self::get_pattern(var_number);
        let base_color = Self::get_base_color(var_number);
        let pattern_color = Self::get_pattern_color(var_number);

        self.fish.water.creature.base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(shape),
        );
        self.fish.water.creature.base().set_entity_data(
            ENTITY_DATA_MARK_VARIANT,
            EntityDataValue::Int(pattern),
        );
        self.fish.water.creature.base().set_entity_data(
            ENTITY_DATA_COLOR,
            EntityDataValue::Byte(base_color as i8),
        );
        self.fish.water.creature.base().set_entity_data(
            ENTITY_DATA_COLOR_2,
            EntityDataValue::Byte(pattern_color as i8),
        );
    }

    /// Get packed variant from components
    pub fn get_packed_variant(pattern: i32, base_color: i32, pattern_color: i32) -> i32 {
        (pattern & 0xFFFF) | ((base_color & 0xFF) << 16) | ((pattern_color & 0xFF) << 24)
    }

    /// Get shape from variant (0-1)
    pub fn get_shape(variant: i32) -> i32 {
        (variant & 0xFF).min(1)
    }

    /// Get pattern from variant (0-5)
    pub fn get_pattern(variant: i32) -> i32 {
        ((variant >> 8) & 0xFF).min(5)
    }

    /// Get base color from variant (0-15)
    pub fn get_base_color(variant: i32) -> u8 {
        let color = ((variant >> 16) & 0xFF) as u8;
        if color <= 15 { color } else { 0 }
    }

    /// Get pattern color from variant (0-15)
    pub fn get_pattern_color(variant: i32) -> u8 {
        let color = ((variant >> 24) & 0xFF) as u8;
        if color <= 15 { color } else { 0 }
    }

    /// Get variant name from variant number
    pub fn get_variant_name(variant: i32) -> &'static str {
        let id = (6 * Self::get_shape(variant) + Self::get_pattern(variant)) as usize;
        if id < Self::VARIANT_NAMES.len() {
            Self::VARIANT_NAMES[id]
        } else {
            "unknown"
        }
    }

    /// Get color name from color ID
    pub fn get_color_name(color_id: u8) -> &'static str {
        let id = color_id as usize;
        if id < Self::COLOR_NAMES.len() {
            Self::COLOR_NAMES[id]
        } else {
            "unknown"
        }
    }

    /// Get predefined variant index (-1 if not predefined)
    pub fn get_predefined_id(variant: i32) -> i32 {
        Self::PREDEFINED_VARIANTS
            .iter()
            .position(|&v| v == variant)
            .map(|i| i as i32)
            .unwrap_or(-1)
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.fish.build_entity_data()
    }
}

impl Leashable for TropicalFishEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.fish.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.fish.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for TropicalFishEntity {
    fn base(&self) -> &EntityBase {
        self.fish.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:tropicalfish"
    }
}

/// Puffer fish entity
///
/// Puffer fish inflate when threatened.
pub struct PufferFishEntity {
    /// Base fish entity
    fish: AbstractFishEntity,
}

impl PufferFishEntity {
    /// Create a new puffer fish entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            fish: AbstractFishEntity::new(geyser_id, "minecraft:pufferfish"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            fish: AbstractFishEntity::with_position(geyser_id, "minecraft:pufferfish", position),
        }
    }

    /// Set puffer fish size from Java metadata
    ///
    /// Based on Java's setPufferfishSize(IntEntityMetadata).
    /// Size 0 = deflated, 1 = half-inflated, 2 = fully inflated
    pub fn set_pufferfish_size(&self, puff_size: i32) {
        use bedrock_protocol_rs::types::EntityDataValue;

        self.fish.water.creature.base().set_entity_data(
            ENTITY_DATA_PUFFED_STATE,
            EntityDataValue::Byte(puff_size as i8),
        );
        self.fish.water.creature.base().set_entity_data(
            ENTITY_DATA_VARIANT,
            EntityDataValue::Int(puff_size),
        );
    }

    /// Build the entity data map for Bedrock SetEntityDataPacket
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.fish.build_entity_data()
    }
}

impl Leashable for PufferFishEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.fish.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.fish.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false
    }
}

impl Entity for PufferFishEntity {
    fn base(&self) -> &EntityBase {
        self.fish.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:pufferfish"
    }
}

/// Squid entity
///
/// Squids are aquatic mobs that can be leashed and have special rotation.
/// Ported from: org/geysermc/geyser/entity/type/living/SquidEntity.java
pub struct SquidEntity {
    /// The water entity this squid wraps
    water: WaterEntity,
    /// Target pitch for smooth rotation
    target_pitch: parking_lot::RwLock<f32>,
    /// Target yaw for smooth rotation
    target_yaw: parking_lot::RwLock<f32>,
}

impl SquidEntity {
    /// Create a new squid entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            water: WaterEntity::new(geyser_id, "minecraft:squid"),
            target_pitch: parking_lot::RwLock::new(0.0),
            target_yaw: parking_lot::RwLock::new(0.0),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            water: WaterEntity::with_position(geyser_id, "minecraft:squid", position),
            target_pitch: parking_lot::RwLock::new(0.0),
            target_yaw: parking_lot::RwLock::new(0.0),
        }
    }

    /// Set motion and update target rotation
    ///
    /// Based on Java's setMotion(Vector3f).
    pub fn set_motion(&self, motion: Vec3f) {
        self.water.creature.base().set_motion(motion);

        // Calculate target rotation from motion
        let horizontal_speed = (motion.x * motion.x + motion.z * motion.z).sqrt();
        let target_pitch = (-horizontal_speed.atan2(motion.y)).to_degrees();
        let target_yaw = (-motion.x.atan2(motion.z)).to_degrees();

        *self.target_pitch.write() = target_pitch;
        *self.target_yaw.write() = target_yaw;
    }

    /// Get target pitch
    pub fn target_pitch(&self) -> f32 {
        *self.target_pitch.read()
    }

    /// Get target yaw
    pub fn target_yaw(&self) -> f32 {
        *self.target_yaw.read()
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.water.creature.base().build_entity_data()
    }
}

impl Leashable for SquidEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.water.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.water.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        true // Squids can be leashed (unlike other water entities)
    }
}

impl Entity for SquidEntity {
    fn base(&self) -> &EntityBase {
        self.water.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:squid"
    }
}

/// Glow squid entity
///
/// Glow squids are glowing variants of squids.
/// Ported from: org/geysermc/geyser/entity/type/living/GlowSquidEntity.java
pub struct GlowSquidEntity {
    /// The squid entity this glow squid wraps
    squid: SquidEntity,
}

impl GlowSquidEntity {
    /// Create a new glow squid entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            squid: SquidEntity::new(geyser_id),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            squid: SquidEntity::with_position(geyser_id, position),
        }
    }

    /// Set motion
    pub fn set_motion(&self, motion: Vec3f) {
        self.squid.set_motion(motion);
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.squid.build_entity_data()
    }
}

impl Leashable for GlowSquidEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.squid.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.squid.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        true
    }
}

impl Entity for GlowSquidEntity {
    fn base(&self) -> &EntityBase {
        self.squid.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:glow_squid"
    }
}

/// Dolphin entity
///
/// Dolphins are aquatic mammals that can be fed fish and led to treasure.
/// Ported from: org/geysermc/geyser/entity/type/living/DolphinEntity.java
pub struct DolphinEntity {
    /// The water entity this dolphin wraps
    water: WaterEntity,
}

impl DolphinEntity {
    /// Create a new dolphin entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            water: WaterEntity::new(geyser_id, "minecraft:dolphin"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            water: WaterEntity::with_position(geyser_id, "minecraft:dolphin", position),
        }
    }

    /// Set baby state
    pub fn set_baby(&self, baby: bool) {
        self.water.creature.base().set_flag(EntityFlag::Baby, baby);
    }

    /// Check if baby
    pub fn is_baby(&self) -> bool {
        self.water.creature.base().get_flag(EntityFlag::Baby)
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.water.creature.base().build_entity_data()
    }
}

impl Leashable for DolphinEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.water.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.water.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        true // Dolphins can be leashed
    }
}

impl Entity for DolphinEntity {
    fn base(&self) -> &EntityBase {
        self.water.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:dolphin"
    }
}

/// Tadpole entity
///
/// Tadpoles are baby frogs that can be fed to speed up growth.
/// Ported from: org/geysermc/geyser/entity/type/living/TadpoleEntity.java
pub struct TadpoleEntity {
    /// The fish entity this tadpole wraps
    fish: AbstractFishEntity,
}

impl TadpoleEntity {
    /// Create a new tadpole entity
    pub fn new(geyser_id: u64) -> Self {
        Self {
            fish: AbstractFishEntity::new(geyser_id, "minecraft:tadpole"),
        }
    }

    /// Create with position
    pub fn with_position(geyser_id: u64, position: Vec3f) -> Self {
        Self {
            fish: AbstractFishEntity::with_position(geyser_id, "minecraft:tadpole", position),
        }
    }

    /// Check if an item is food for tadpoles (slime balls)
    ///
    /// Based on Java's isFood() which checks ItemTag.FROG_FOOD.
    pub fn is_food(item_id: &str) -> bool {
        // Tadpoles eat slime balls (FROG_FOOD tag)
        item_id == "minecraft:slime_ball"
    }

    /// Build entity data
    pub fn build_entity_data(&self) -> bedrock_protocol_rs::types::EntityDataMap {
        self.fish.build_entity_data()
    }
}

impl Leashable for TadpoleEntity {
    fn set_leash_holder_bedrock_id(&self, bedrock_id: i64) {
        self.fish.set_leash_holder_bedrock_id(bedrock_id);
    }

    fn leash_holder_bedrock_id(&self) -> i64 {
        self.fish.leash_holder_bedrock_id()
    }

    fn can_be_leashed(&self) -> bool {
        false // Tadpoles cannot be leashed
    }
}

impl Entity for TadpoleEntity {
    fn base(&self) -> &EntityBase {
        self.fish.base()
    }

    fn bedrock_entity_type(&self) -> &'static str {
        "minecraft:tadpole"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_water_entity_creation() {
        let water = WaterEntity::new(123, "minecraft:squid");
        assert_eq!(water.geyser_id(), 123);
        assert!(!water.can_be_leashed());
    }

    #[test]
    fn test_abstract_fish_creation() {
        let fish = AbstractFishEntity::new(456, "minecraft:cod");
        assert_eq!(fish.geyser_id(), 456);
        assert!(!fish.can_be_leashed());
        // Check fish flags are set
        assert!(fish.water.creature.base().get_flag(EntityFlag::CanSwim));
        assert!(fish.water.creature.base().get_flag(EntityFlag::Breathing));
        assert!(!fish.water.creature.base().get_flag(EntityFlag::HasGravity));
    }

    #[test]
    fn test_tropical_fish_creation() {
        let fish = TropicalFishEntity::new(789);
        assert_eq!(fish.geyser_id(), 789);
        assert_eq!(fish.bedrock_entity_type(), "minecraft:tropicalfish");
    }

    #[test]
    fn test_tropical_fish_variant() {
        // Test variant decoding for a simple variant
        // Variant 0: shape=0, pattern=0, base_color=0, pattern_color=0
        let variant = 0;
        assert_eq!(TropicalFishEntity::get_shape(variant), 0);
        assert_eq!(TropicalFishEntity::get_pattern(variant), 0);
        assert_eq!(TropicalFishEntity::get_base_color(variant), 0);
        assert_eq!(TropicalFishEntity::get_pattern_color(variant), 0);

        // Variant with shape=1, pattern=2, base=3, pattern_color=4
        // = 1 | (2<<8) | (3<<16) | (4<<24) = 1 + 512 + 196608 + 67108864 = 67305985
        let variant2 = 67305985;
        assert_eq!(TropicalFishEntity::get_shape(variant2), 1);
        assert_eq!(TropicalFishEntity::get_pattern(variant2), 2);
        assert_eq!(TropicalFishEntity::get_base_color(variant2), 3);
        assert_eq!(TropicalFishEntity::get_pattern_color(variant2), 4);
    }

    #[test]
    fn test_tropical_fish_variant_name() {
        // Shape 0, pattern 0 = index 0 = "kob"
        assert_eq!(TropicalFishEntity::get_variant_name(0), "kob");
        // Shape 0, pattern 1 = index 1 = "sunstreak"
        assert_eq!(TropicalFishEntity::get_variant_name(256), "sunstreak");
        // Shape 1, pattern 0 = index 6 = "flopper"
        assert_eq!(TropicalFishEntity::get_variant_name(1), "flopper");
    }

    #[test]
    fn test_tropical_fish_predefined() {
        // First predefined variant
        assert_eq!(TropicalFishEntity::get_predefined_id(117506305), 0);
        // Not predefined
        assert_eq!(TropicalFishEntity::get_predefined_id(12345), -1);
    }

    #[test]
    fn test_tropical_fish_color_names() {
        assert_eq!(TropicalFishEntity::get_color_name(0), "white");
        assert_eq!(TropicalFishEntity::get_color_name(15), "black");
    }

    #[test]
    fn test_puffer_fish_creation() {
        let fish = PufferFishEntity::new(111);
        assert_eq!(fish.geyser_id(), 111);
        assert_eq!(fish.bedrock_entity_type(), "minecraft:pufferfish");
    }

    #[test]
    fn test_puffer_fish_size() {
        use bedrock_protocol_rs::types::EntityDataValue;

        let fish = PufferFishEntity::new(1);
        fish.set_pufferfish_size(2); // Fully inflated

        let data = fish.build_entity_data();
        assert!(matches!(
            data.entries.get(&ENTITY_DATA_VARIANT),
            Some(EntityDataValue::Int(2))
        ));
    }

    #[test]
    fn test_squid_creation() {
        let squid = SquidEntity::new(100);
        assert_eq!(squid.geyser_id(), 100);
        assert_eq!(squid.bedrock_entity_type(), "minecraft:squid");
        assert!(squid.can_be_leashed()); // Squids can be leashed
    }

    #[test]
    fn test_squid_motion_rotation() {
        let squid = SquidEntity::new(1);

        // Set motion pointing up and forward
        squid.set_motion(Vec3f { x: 0.0, y: 1.0, z: 1.0 });

        // Target rotation should be calculated from motion
        let pitch = squid.target_pitch();
        let yaw = squid.target_yaw();

        // Yaw should point in the -Z direction (motion.z > 0)
        assert!(yaw != 0.0 || pitch != 0.0, "Rotation should be non-zero");
    }

    #[test]
    fn test_glow_squid_creation() {
        let glow_squid = GlowSquidEntity::new(200);
        assert_eq!(glow_squid.geyser_id(), 200);
        assert_eq!(glow_squid.bedrock_entity_type(), "minecraft:glow_squid");
        assert!(glow_squid.can_be_leashed());
    }

    #[test]
    fn test_glow_squid_inherits_motion() {
        let glow_squid = GlowSquidEntity::new(1);
        glow_squid.set_motion(Vec3f { x: 1.0, y: 0.0, z: 0.0 });

        // Should update underlying squid's rotation
        let data = glow_squid.build_entity_data();
        assert!(data.entries.len() > 0);
    }

    #[test]
    fn test_dolphin_creation() {
        let dolphin = DolphinEntity::new(300);
        assert_eq!(dolphin.geyser_id(), 300);
        assert_eq!(dolphin.bedrock_entity_type(), "minecraft:dolphin");
        assert!(dolphin.can_be_leashed()); // Dolphins can be leashed
    }

    #[test]
    fn test_dolphin_baby() {
        let dolphin = DolphinEntity::new(1);
        assert!(!dolphin.is_baby());

        dolphin.set_baby(true);
        assert!(dolphin.is_baby());

        dolphin.set_baby(false);
        assert!(!dolphin.is_baby());
    }

    #[test]
    fn test_tadpole_creation() {
        let tadpole = TadpoleEntity::new(400);
        assert_eq!(tadpole.geyser_id(), 400);
        assert_eq!(tadpole.bedrock_entity_type(), "minecraft:tadpole");
        assert!(!tadpole.can_be_leashed()); // Tadpoles cannot be leashed
    }

    #[test]
    fn test_tadpole_food() {
        assert!(TadpoleEntity::is_food("minecraft:slime_ball"));
        assert!(!TadpoleEntity::is_food("minecraft:wheat"));
        assert!(!TadpoleEntity::is_food("minecraft:cod"));
    }
}
