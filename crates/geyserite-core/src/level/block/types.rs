//! Block type definitions
//!
//! Ported from: org/geysermc/geyser/level/block/type/Block.java

use crate::level::physics::PistonBehavior;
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

/// The state of a Java block. What it means follows from its id, see
/// [`JavaBlock`](super::java_block::JavaBlock).
///
/// Ported from: org/geysermc/geyser/level/block/type/BlockState.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BlockState {
    java_id: i32,
}

impl BlockState {
    pub fn from_java_id(java_id: i32) -> Self {
        Self { java_id }
    }

    pub fn java_id(&self) -> i32 {
        self.java_id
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
