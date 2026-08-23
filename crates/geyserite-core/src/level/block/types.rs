//! Block type definitions
//!
//! Ported from:
//! - org/geysermc/geyser/level/block/type/Block.java
//! - org/geysermc/geyser/level/block/type/BannerBlock.java
//! - org/geysermc/geyser/level/block/type/BedBlock.java
//! - org/geysermc/geyser/level/block/type/WaterBlock.java
//! - org/geysermc/geyser/level/block/type/WallSkullBlock.java
//!
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/level/block/type
//!
//! Defines specialized block types with extra data.

use crate::level::physics::{Direction, PistonBehavior};
use geyserite_protocol_java::data::BlockEntityType;

/// Base block definition
///
/// Represents a Minecraft block type with its properties.
#[derive(Debug, Clone)]
pub struct Block {
    /// Java Edition identifier (e.g., "minecraft:stone")
    pub java_identifier: String,
    /// Whether this block requires special handling
    pub requires_special_handling: bool,
    /// Whether this block is air
    pub is_air: bool,
    /// Whether this block has block entity
    pub has_block_entity: bool,
    /// Block hardness / break time. `-1.0` means unbreakable; Java's `float` field default of
    /// `0.0` (never explicitly set) means an instant break. See `Block.destroyTime()`.
    pub destroy_time: f32,
    /// Whether the correct tool must be used to get drops from this block.
    pub requires_correct_tool_for_drops: bool,
    /// Block (not block-state) registry ID, used for tag/`HolderSet` membership checks (see
    /// `Block.is(session, HolderSet)`). `-1` means unassigned/unknown.
    pub java_id: i32,
}

impl Block {
    /// Create a new block
    pub fn new(java_identifier: impl Into<String>) -> Self {
        Self {
            java_identifier: java_identifier.into(),
            requires_special_handling: false,
            is_air: false,
            has_block_entity: false,
            destroy_time: 0.0,
            requires_correct_tool_for_drops: false,
            java_id: -1,
        }
    }

    /// Create with builder
    pub fn with_builder(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            java_identifier: java_identifier.into(),
            requires_special_handling: builder.requires_special_handling,
            is_air: builder.is_air,
            has_block_entity: builder.has_block_entity,
            destroy_time: builder.destroy_time,
            requires_correct_tool_for_drops: builder.requires_correct_tool_for_drops,
            java_id: -1,
        }
    }

    /// Block hardness / break time. Ported from: `Block.destroyTime()`.
    pub fn destroy_time(&self) -> f32 {
        self.destroy_time
    }

    /// Ported from: `Block.requiresCorrectToolForDrops()`.
    pub fn requires_correct_tool_for_drops(&self) -> bool {
        self.requires_correct_tool_for_drops
    }

    /// Whether this block is a member of the given `HolderSet` (direct block-registry IDs, or
    /// a resolved tag). Ported from: `Block.is(GeyserSession, HolderSet)`.
    pub fn is(&self, session: &crate::session::GeyserSession, holder_set: &geyserite_protocol_java::data::component::HolderSet) -> bool {
        use geyserite_protocol_java::data::component::HolderSet;
        use geyserite_protocol_java::data::ResourceKey;

        match holder_set {
            HolderSet::Direct(ids) => ids.contains(&self.java_id),
            HolderSet::Tag(tag) => session
                .tag_cache()
                .is_block_in_tag(&ResourceKey::parse(tag), self.java_id),
        }
    }
}

/// Builder for Block
#[derive(Debug, Clone)]
pub struct BlockBuilder {
    /// Whether special handling is required
    pub requires_special_handling: bool,
    /// Whether this is an air block
    pub is_air: bool,
    /// Whether this has block entity
    pub has_block_entity: bool,
    /// Whether correct tool is required for drops
    pub requires_correct_tool_for_drops: bool,
    /// Block destroy time
    pub destroy_time: f32,
    /// Piston push reaction
    pub push_reaction: PistonBehavior,
    /// Block entity type
    pub block_entity_type: Option<BlockEntityType>,
    /// Java block state ID (for blocks that need specific IDs)
    pub java_id: Option<i32>,
    /// Block state properties
    pub properties: Vec<BlockProperty>,
}

/// Block property definition
///
/// Represents a property that can vary between block states.
#[derive(Debug, Clone)]
pub enum BlockProperty {
    /// Boolean property (e.g., "waterlogged", "powered")
    Boolean { name: String },
    /// Integer property with range (e.g., "age" 0-7)
    Integer { name: String, min: i32, max: i32 },
    /// Enum property with allowed values (e.g., "facing" with north/south/east/west)
    Enum { name: String, values: Vec<String> },
}

impl BlockProperty {
    /// Create a boolean property
    pub fn boolean(name: impl Into<String>) -> Self {
        Self::Boolean { name: name.into() }
    }

    /// Create an integer property with range
    pub fn integer(name: impl Into<String>, min: i32, max: i32) -> Self {
        Self::Integer { name: name.into(), min, max }
    }

    /// Create an enum property with allowed values
    pub fn enumeration(name: impl Into<String>, values: Vec<String>) -> Self {
        Self::Enum { name: name.into(), values }
    }

    /// Get the property name
    pub fn name(&self) -> &str {
        match self {
            Self::Boolean { name } => name,
            Self::Integer { name, .. } => name,
            Self::Enum { name, .. } => name,
        }
    }

    /// Get the number of possible values for this property
    pub fn value_count(&self) -> usize {
        match self {
            Self::Boolean { .. } => 2,
            Self::Integer { min, max, .. } => ((max - min) + 1) as usize,
            Self::Enum { values, .. } => values.len(),
        }
    }
}

impl Default for BlockBuilder {
    fn default() -> Self {
        Self {
            requires_special_handling: false,
            is_air: false,
            has_block_entity: false,
            requires_correct_tool_for_drops: false,
            destroy_time: 0.0,
            push_reaction: PistonBehavior::Normal,
            block_entity_type: None,
            java_id: None,
            properties: Vec::new(),
        }
    }
}

impl BlockBuilder {
    /// Create a new builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set requires special handling
    pub fn requires_special_handling(mut self) -> Self {
        self.requires_special_handling = true;
        self
    }

    /// Set is air
    pub fn is_air(mut self) -> Self {
        self.is_air = true;
        self
    }

    /// Set has block entity
    pub fn has_block_entity(mut self) -> Self {
        self.has_block_entity = true;
        self
    }

    /// Set requires correct tool for drops
    pub fn requires_correct_tool_for_drops(mut self) -> Self {
        self.requires_correct_tool_for_drops = true;
        self
    }

    /// Set destroy time (hardness)
    pub fn destroy_time(mut self, time: f32) -> Self {
        self.destroy_time = time;
        self
    }

    /// Set piston push reaction
    pub fn push_reaction(mut self, reaction: PistonBehavior) -> Self {
        self.push_reaction = reaction;
        self
    }

    /// Set piston push reaction from string name
    pub fn push_reaction_by_name(mut self, name: &str) -> Self {
        self.push_reaction = PistonBehavior::by_name(name);
        self
    }

    /// Set block entity type
    pub fn set_block_entity(mut self, entity_type: BlockEntityType) -> Self {
        self.block_entity_type = Some(entity_type);
        self.has_block_entity = true;
        self
    }

    /// Set Java block state ID
    pub fn java_id(mut self, id: i32) -> Self {
        self.java_id = Some(id);
        self
    }

    /// Add boolean property
    pub fn boolean_state(mut self, property: &str) -> Self {
        self.properties.push(BlockProperty::boolean(property));
        self
    }

    /// Add integer property with range
    pub fn int_state(mut self, property: &str, min: i32, max: i32) -> Self {
        self.properties.push(BlockProperty::integer(property, min, max));
        self
    }

    /// Add enum property with allowed values
    pub fn enum_state(mut self, property: &str, values: &[&str]) -> Self {
        self.properties.push(BlockProperty::enumeration(
            property,
            values.iter().map(|s| s.to_string()).collect(),
        ));
        self
    }

    /// Get the total number of block states this builder will create
    ///
    /// This is the Cartesian product of all property values.
    pub fn state_count(&self) -> usize {
        if self.properties.is_empty() {
            1
        } else {
            self.properties.iter().map(|p| p.value_count()).product()
        }
    }
}

/// Banner block with dye color
///
/// Ported from: BannerBlock.java
#[derive(Debug, Clone)]
pub struct BannerBlock {
    /// Base block data
    pub base: Block,
    /// Dye color (0-15 for Minecraft dye colors)
    pub dye_color: i32,
}

impl BannerBlock {
    /// Create a new banner block
    pub fn new(java_identifier: impl Into<String>, dye_color: i32, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
            dye_color,
        }
    }

    /// Get the dye color
    pub fn dye_color(&self) -> i32 {
        self.dye_color
    }
}

/// Bed block with dye color
///
/// Ported from: BedBlock.java
#[derive(Debug, Clone)]
pub struct BedBlock {
    /// Base block data
    pub base: Block,
    /// Dye color (0-15 for Minecraft dye colors)
    pub dye_color: i32,
}

impl BedBlock {
    /// Create a new bed block
    pub fn new(java_identifier: impl Into<String>, dye_color: i32, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
            dye_color,
        }
    }

    /// Get the dye color
    pub fn dye_color(&self) -> i32 {
        self.dye_color
    }
}

/// Dye color enum for banner and bed blocks
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum DyeColor {
    White = 0,
    Orange = 1,
    Magenta = 2,
    LightBlue = 3,
    Yellow = 4,
    Lime = 5,
    Pink = 6,
    Gray = 7,
    LightGray = 8,
    Cyan = 9,
    Purple = 10,
    Blue = 11,
    Brown = 12,
    Green = 13,
    Red = 14,
    Black = 15,
}

impl DyeColor {
    /// Get from ordinal
    pub fn from_ordinal(ordinal: i32) -> Option<Self> {
        match ordinal {
            0 => Some(Self::White),
            1 => Some(Self::Orange),
            2 => Some(Self::Magenta),
            3 => Some(Self::LightBlue),
            4 => Some(Self::Yellow),
            5 => Some(Self::Lime),
            6 => Some(Self::Pink),
            7 => Some(Self::Gray),
            8 => Some(Self::LightGray),
            9 => Some(Self::Cyan),
            10 => Some(Self::Purple),
            11 => Some(Self::Blue),
            12 => Some(Self::Brown),
            13 => Some(Self::Green),
            14 => Some(Self::Red),
            15 => Some(Self::Black),
            _ => None,
        }
    }

    /// Get ordinal value
    pub fn ordinal(self) -> i32 {
        self as i32
    }

    /// Get the Bedrock color ID (inverted order)
    ///
    /// Bedrock uses inverse order for some colors.
    pub fn bedrock_id(self) -> i32 {
        15 - self.ordinal()
    }

    /// Get from Bedrock color ID
    pub fn from_bedrock_id(id: i32) -> Option<Self> {
        Self::from_ordinal(15 - id)
    }
}

impl Default for DyeColor {
    fn default() -> Self {
        Self::White
    }
}

/// Button block
///
/// Ported from: org/geysermc/geyser/level/block/type/ButtonBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/ButtonBlock.java
#[derive(Debug, Clone)]
pub struct ButtonBlock {
    /// Base block properties
    pub base: Block,
}

impl ButtonBlock {
    /// Create a new button block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }

    /// Get the Java identifier
    pub fn java_identifier(&self) -> &str {
        &self.base.java_identifier
    }
}

/// Slab block type
#[derive(Debug, Clone)]
pub struct SlabBlock {
    /// Base block properties
    pub base: Block,
    /// Whether this is a double slab
    pub is_double: bool,
}

impl SlabBlock {
    /// Create a new slab block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
            is_double: false,
        }
    }

    /// Create a double slab
    pub fn double(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
            is_double: true,
        }
    }
}

/// Door block type
#[derive(Debug, Clone)]
pub struct DoorBlock {
    /// Base block properties
    pub base: Block,
}

impl DoorBlock {
    /// Create a new door block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }
}

/// Fence gate block type
#[derive(Debug, Clone)]
pub struct FenceGateBlock {
    /// Base block properties
    pub base: Block,
}

impl FenceGateBlock {
    /// Create a new fence gate block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }
}

/// Stairs block type
#[derive(Debug, Clone)]
pub struct StairsBlock {
    /// Base block properties
    pub base: Block,
}

impl StairsBlock {
    /// Create a new stairs block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }
}

/// Trapdoor block type
#[derive(Debug, Clone)]
pub struct TrapdoorBlock {
    /// Base block properties
    pub base: Block,
}

impl TrapdoorBlock {
    /// Create a new trapdoor block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }
}

/// Pressure plate block type
#[derive(Debug, Clone)]
pub struct PressurePlateBlock {
    /// Base block properties
    pub base: Block,
}

impl PressurePlateBlock {
    /// Create a new pressure plate block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }
}

/// Furnace block type
///
/// Ported from: org/geysermc/geyser/level/block/type/FurnaceBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/FurnaceBlock.java
#[derive(Debug, Clone)]
pub struct FurnaceBlock {
    /// Base block properties
    pub base: Block,
}

impl FurnaceBlock {
    /// Create a new furnace block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }
}

/// Water block type
///
/// Ported from: org/geysermc/geyser/level/block/type/WaterBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/WaterBlock.java
#[derive(Debug, Clone)]
pub struct WaterBlock {
    /// Base block properties
    pub base: Block,
}

impl WaterBlock {
    /// Create a new water block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }
}

/// Flower pot block with plant content
///
/// Ported from: org/geysermc/geyser/level/block/type/FlowerPotBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/FlowerPotBlock.java
#[derive(Debug, Clone)]
pub struct FlowerPotBlock {
    /// Base block data
    pub base: Block,
    /// The flower/plant inside the pot (AIR if empty)
    pub flower: Box<Block>,
}

impl FlowerPotBlock {
    /// Create a new flower pot block
    pub fn new(java_identifier: impl Into<String>, flower: Block, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
            flower: Box::new(flower),
        }
    }

    /// Get the flower block
    pub fn flower(&self) -> &Block {
        &self.flower
    }
}

/// Piston block (normal or sticky)
///
/// Ported from: org/geysermc/geyser/level/block/type/PistonBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/PistonBlock.java
#[derive(Debug, Clone)]
pub struct PistonBlock {
    /// Base block data
    pub base: Block,
}

impl PistonBlock {
    /// Create a new piston block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }
}

/// Block state representation
///
/// Ported from: org/geysermc/geyser/level/block/type/BlockState.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/BlockState.java
#[derive(Debug, Clone)]
pub struct BlockState {
    /// The block this state belongs to
    block_id: i32,
    /// Java block state ID
    java_id: i32,
    /// Property values
    states: Option<std::sync::Arc<[StateValue]>>,
}

/// A property value that can be compared
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum StateValue {
    Bool(bool),
    Int(i32),
    String(String),
}

impl StateValue {
    /// Get as string for display
    pub fn as_str(&self) -> String {
        match self {
            StateValue::Bool(b) => b.to_string(),
            StateValue::Int(i) => i.to_string(),
            StateValue::String(s) => s.clone(),
        }
    }
}

impl BlockState {
    /// Create a block state with no properties
    pub fn new(block_id: i32, java_id: i32) -> Self {
        Self {
            block_id,
            java_id,
            states: None,
        }
    }

    /// Create a block state with properties
    pub fn with_states(block_id: i32, java_id: i32, states: Vec<StateValue>) -> Self {
        Self {
            block_id,
            java_id,
            states: Some(states.into()),
        }
    }

    /// Get the block ID
    pub fn block_id(&self) -> i32 {
        self.block_id
    }

    /// Get the Java block state ID
    pub fn java_id(&self) -> i32 {
        self.java_id
    }

    /// Get property states
    pub fn states(&self) -> Option<&[StateValue]> {
        self.states.as_deref()
    }

    /// Check if this state is for a specific block
    pub fn is_block(&self, block_id: i32) -> bool {
        self.block_id == block_id
    }

    /// Create a block state from a Java block state ID
    ///
    /// This creates a minimal block state. For full block state lookup,
    /// use the block registry when available.
    ///
    /// Note: The block_id will be 0 (unknown) since we don't have registry
    /// access here. Use BlockRegistries::BLOCK_STATES.get() for full lookup.
    pub fn from_java_id(java_id: i32) -> Self {
        // Block ID 0 indicates unknown block type - caller should use registry
        // for proper block resolution when full state information is needed
        Self {
            block_id: 0,
            java_id,
            states: None,
        }
    }
}

/// Wall skull block
///
/// Ported from: org/geysermc/geyser/level/block/type/WallSkullBlock.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/level/block/type/WallSkullBlock.java
#[derive(Debug, Clone)]
pub struct WallSkullBlock {
    /// Base block data
    pub base: Block,
}

impl WallSkullBlock {
    /// Create a new wall skull block
    pub fn new(java_identifier: impl Into<String>, builder: BlockBuilder) -> Self {
        Self {
            base: Block::with_builder(java_identifier, builder),
        }
    }

    /// Get the rotation degrees for a given direction
    ///
    /// # Parameters
    /// - `direction`: The horizontal facing direction
    ///
    /// # Returns
    /// The rotation in degrees based on the direction
    pub fn get_degrees(direction: Direction) -> i32 {
        match direction {
            Direction::North => 180,
            Direction::West => 90,
            Direction::East => 270,
            Direction::South => 0,
            _ => panic!("Invalid direction for wall skull: {:?}", direction),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_block_creation() {
        let block = Block::new("minecraft:stone");
        assert_eq!(block.java_identifier, "minecraft:stone");
        assert!(!block.is_air);
    }

    #[test]
    fn test_banner_block() {
        let banner = BannerBlock::new("minecraft:white_banner", 0, BlockBuilder::new());
        assert_eq!(banner.dye_color(), 0);
    }

    #[test]
    fn test_bed_block() {
        let bed = BedBlock::new("minecraft:red_bed", 14, BlockBuilder::new());
        assert_eq!(bed.dye_color(), 14);
    }

    #[test]
    fn test_dye_color() {
        assert_eq!(DyeColor::White.ordinal(), 0);
        assert_eq!(DyeColor::Black.ordinal(), 15);
        assert_eq!(DyeColor::from_ordinal(14), Some(DyeColor::Red));
    }

    #[test]
    fn test_dye_color_bedrock() {
        // Bedrock uses inverted order
        assert_eq!(DyeColor::White.bedrock_id(), 15);
        assert_eq!(DyeColor::Black.bedrock_id(), 0);
    }

    #[test]
    fn test_block_state() {
        let state = BlockState::new(1, 100);
        assert_eq!(state.block_id(), 1);
        assert_eq!(state.java_id(), 100);
    }

    #[test]
    fn test_furnace_block() {
        let furnace = FurnaceBlock::new("minecraft:furnace", BlockBuilder::new());
        assert_eq!(furnace.base.java_identifier, "minecraft:furnace");
    }

    #[test]
    fn test_water_block() {
        let water = WaterBlock::new("minecraft:water", BlockBuilder::new());
        assert_eq!(water.base.java_identifier, "minecraft:water");
    }

    #[test]
    fn test_wall_skull_block_degrees() {
        assert_eq!(WallSkullBlock::get_degrees(Direction::North), 180);
        assert_eq!(WallSkullBlock::get_degrees(Direction::West), 90);
        assert_eq!(WallSkullBlock::get_degrees(Direction::East), 270);
        assert_eq!(WallSkullBlock::get_degrees(Direction::South), 0);
    }

    #[test]
    fn test_wall_skull_block_creation() {
        let skull = WallSkullBlock::new("minecraft:skeleton_wall_skull", BlockBuilder::new());
        assert_eq!(skull.base.java_identifier, "minecraft:skeleton_wall_skull");
    }

    #[test]
    fn test_block_property_boolean() {
        let prop = BlockProperty::boolean("waterlogged");
        assert_eq!(prop.name(), "waterlogged");
        assert_eq!(prop.value_count(), 2);
    }

    #[test]
    fn test_block_property_integer() {
        let prop = BlockProperty::integer("age", 0, 7);
        assert_eq!(prop.name(), "age");
        assert_eq!(prop.value_count(), 8);
    }

    #[test]
    fn test_block_property_enum() {
        let prop = BlockProperty::enumeration(
            "facing",
            vec!["north".to_string(), "south".to_string(), "east".to_string(), "west".to_string()],
        );
        assert_eq!(prop.name(), "facing");
        assert_eq!(prop.value_count(), 4);
    }

    #[test]
    fn test_block_builder_state_count() {
        // No properties = 1 state
        let builder = BlockBuilder::new();
        assert_eq!(builder.state_count(), 1);

        // One boolean = 2 states
        let builder = BlockBuilder::new().boolean_state("powered");
        assert_eq!(builder.state_count(), 2);

        // Two booleans = 4 states
        let builder = BlockBuilder::new()
            .boolean_state("powered")
            .boolean_state("waterlogged");
        assert_eq!(builder.state_count(), 4);

        // Boolean + enum (4 values) = 8 states
        let builder = BlockBuilder::new()
            .boolean_state("powered")
            .enum_state("facing", &["north", "south", "east", "west"]);
        assert_eq!(builder.state_count(), 8);
    }

    #[test]
    fn test_block_builder_piston_behavior() {
        let builder = BlockBuilder::new().push_reaction(PistonBehavior::Destroy);
        assert_eq!(builder.push_reaction, PistonBehavior::Destroy);

        let builder = BlockBuilder::new().push_reaction_by_name("block");
        assert_eq!(builder.push_reaction, PistonBehavior::Block);
    }

    #[test]
    fn test_block_builder_block_entity() {
        let builder = BlockBuilder::new().set_block_entity(BlockEntityType::Chest);
        assert!(builder.has_block_entity);
        assert_eq!(builder.block_entity_type, Some(BlockEntityType::Chest));
    }
}
