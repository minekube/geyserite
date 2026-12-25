//! Command data types for Java Edition Brigadier commands
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/command

crate::packet::numbered! {
    /// Command node type
    ///
    /// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/CommandType.java
    enum CommandType: i32 {
        Root, Literal, Argument,
    }
}

crate::packet::numbered! {
    /// Command argument parser type
    ///
    /// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/CommandParser.java
    enum CommandParser: i32 {
        Angle, BlockPos, BlockPredicate, BlockState, Bool, ColumnPos, Component,
        ContextFloatProvider, ContextIntProvider, Dialog, Dimension, Double, Entity, EntityAnchor,
        Feature, Float, FloatRange, Function, GameProfile, Gamemode, GreedyString, Heightmap,
        HexColor, IntRange, Integer, ItemPredicate, ItemSlot, ItemSlots, ItemStack, Long,
        LootModifier, LootPredicate, LootTable, Message, NbtCompoundTag, NbtPath, NbtTag, Objective,
        ObjectiveCriteria, Operation, Particle, Pattern, QuotedString, Resource, ResourceLocation,
        ResourceOrTag, ResourceSelector, Rotation, ScoreHolder, ScoreboardSlot, SlotSource, Style,
        SwingAnimation, Swizzle, Team, TeamColor, TemplateMirror, TemplateRotation, Time, Uuid,
        Vec2, Vec3, Word,
    }
}

impl CommandParser {
    pub fn to_id(self) -> i32 {
        self as i32
    }
}

/// Where the suggestions of an argument come from
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/SuggestionType.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuggestionType {
    AskServer,
    AvailableSounds,
    SummonableEntities,
    PostEffects,
    /// The suggestions themselves, `CommandNode.literalSuggestions` in Java
    Literal(Vec<String>),
}

/// Command argument properties
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/properties/
#[derive(Debug, Clone, PartialEq)]
pub enum CommandProperties {
    /// No properties
    None,
    /// Float range properties
    Float { min: f32, max: f32 },
    /// Double range properties
    Double { min: f64, max: f64 },
    /// Integer range properties, also of a time
    Integer { min: i32, max: i32 },
    /// Long range properties
    Long { min: i64, max: i64 },
    /// Entity selector properties
    Entity {
        single_target: bool,
        players_only: bool,
    },
    /// Score holder properties
    ScoreHolder { allow_multiple: bool },
    /// Resource/registry properties
    Resource { registry_key: String },
    /// Properties of the parsers that are checked against a loot context
    Validatable { loot_context_param_id: i32 },
    /// The regular expression a string must match, in Java's syntax, and the component to show if
    /// it does not
    Pattern {
        pattern: String,
        error_message: Option<String>,
    },
    /// Whether whole numbers mean the center of a block
    Vector { center_correct: bool },
}

impl Default for CommandProperties {
    fn default() -> Self {
        Self::None
    }
}

/// A node in the command tree (Brigadier)
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/CommandNode.java
#[derive(Debug, Clone)]
pub struct CommandNode {
    /// Type of command node
    pub node_type: CommandType,
    /// Whether the node is executable (constitutes a valid command)
    pub executable: bool,
    /// Whether restricted commands are allowed
    pub allows_restricted: bool,
    /// Indices of child nodes
    pub child_indices: Vec<i32>,
    /// Redirect index (for aliases)
    pub redirect_index: Option<i32>,
    /// Name of the node (for LITERAL and ARGUMENT types)
    pub name: Option<String>,
    /// Parser for argument nodes
    pub parser: Option<CommandParser>,
    /// Properties for the parser
    pub properties: CommandProperties,
    /// Suggestion type for arguments
    pub suggestion_type: Option<SuggestionType>,
}

impl Default for CommandNode {
    fn default() -> Self {
        Self {
            node_type: CommandType::Root,
            executable: false,
            allows_restricted: false,
            child_indices: Vec::new(),
            redirect_index: None,
            name: None,
            parser: None,
            properties: CommandProperties::None,
            suggestion_type: None,
        }
    }
}

impl CommandNode {
    /// Create a new root node
    pub fn root() -> Self {
        Self::default()
    }

    /// Create a new literal node
    pub fn literal(name: &str) -> Self {
        Self {
            node_type: CommandType::Literal,
            name: Some(name.to_string()),
            ..Default::default()
        }
    }

    /// Create a new argument node
    pub fn argument(name: &str, parser: CommandParser) -> Self {
        Self {
            node_type: CommandType::Argument,
            name: Some(name.to_string()),
            parser: Some(parser),
            ..Default::default()
        }
    }

    /// Get the name of this node (empty string for root nodes)
    pub fn get_name(&self) -> &str {
        self.name.as_deref().unwrap_or("")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ids() {
        assert_eq!(CommandType::from_id(2), Some(CommandType::Argument));
        assert_eq!(CommandType::from_id(3), None);
        assert_eq!(CommandParser::VALUES.len(), 63);
        assert_eq!(CommandParser::from_id(0), Some(CommandParser::Angle));
        assert_eq!(CommandParser::from_id(62), Some(CommandParser::Word));
        assert_eq!(CommandParser::from_id(63), None);
    }

    #[test]
    fn test_command_node_constructors() {
        let root = CommandNode::root();
        assert_eq!(root.node_type, CommandType::Root);
        assert!(root.name.is_none());

        let literal = CommandNode::literal("test");
        assert_eq!(literal.node_type, CommandType::Literal);
        assert_eq!(literal.get_name(), "test");

        let argument = CommandNode::argument("value", CommandParser::Integer);
        assert_eq!(argument.node_type, CommandType::Argument);
        assert_eq!(argument.parser, Some(CommandParser::Integer));
    }
}
