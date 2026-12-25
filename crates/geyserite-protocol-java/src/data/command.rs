//! Command data types for Java Edition Brigadier commands
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/data/game/command

/// Command node type
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/CommandType.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum CommandType {
    #[default]
    Root = 0,
    Literal = 1,
    Argument = 2,
}

impl CommandType {
    pub fn from_id(id: u8) -> Self {
        match id {
            0 => Self::Root,
            1 => Self::Literal,
            2 => Self::Argument,
            _ => Self::Root,
        }
    }
}

/// Command argument parser type
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/CommandParser.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum CommandParser {
    Bool = 0,
    Float = 1,
    Double = 2,
    Integer = 3,
    Long = 4,
    String = 5,
    Entity = 6,
    GameProfile = 7,
    BlockPos = 8,
    ColumnPos = 9,
    Vec3 = 10,
    Vec2 = 11,
    BlockState = 12,
    BlockPredicate = 13,
    ItemStack = 14,
    ItemPredicate = 15,
    Color = 16,
    HexColor = 17,
    Component = 18,
    Style = 19,
    Message = 20,
    NbtCompoundTag = 21,
    NbtTag = 22,
    NbtPath = 23,
    Objective = 24,
    ObjectiveCriteria = 25,
    Operation = 26,
    Particle = 27,
    Angle = 28,
    Rotation = 29,
    ScoreboardSlot = 30,
    ScoreHolder = 31,
    Swizzle = 32,
    Team = 33,
    ItemSlot = 34,
    ItemSlots = 35,
    ResourceLocation = 36,
    Function = 37,
    EntityAnchor = 38,
    IntRange = 39,
    FloatRange = 40,
    Dimension = 41,
    Gamemode = 42,
    Time = 43,
    ResourceOrTag = 44,
    ResourceOrTagKey = 45,
    Resource = 46,
    ResourceKey = 47,
    ResourceSelector = 48,
    TemplateMirror = 49,
    TemplateRotation = 50,
    Heightmap = 51,
    LootTable = 52,
    LootPredicate = 53,
    LootModifier = 54,
    Dialog = 55,
    Uuid = 56,
}

impl CommandParser {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::Bool),
            1 => Some(Self::Float),
            2 => Some(Self::Double),
            3 => Some(Self::Integer),
            4 => Some(Self::Long),
            5 => Some(Self::String),
            6 => Some(Self::Entity),
            7 => Some(Self::GameProfile),
            8 => Some(Self::BlockPos),
            9 => Some(Self::ColumnPos),
            10 => Some(Self::Vec3),
            11 => Some(Self::Vec2),
            12 => Some(Self::BlockState),
            13 => Some(Self::BlockPredicate),
            14 => Some(Self::ItemStack),
            15 => Some(Self::ItemPredicate),
            16 => Some(Self::Color),
            17 => Some(Self::HexColor),
            18 => Some(Self::Component),
            19 => Some(Self::Style),
            20 => Some(Self::Message),
            21 => Some(Self::NbtCompoundTag),
            22 => Some(Self::NbtTag),
            23 => Some(Self::NbtPath),
            24 => Some(Self::Objective),
            25 => Some(Self::ObjectiveCriteria),
            26 => Some(Self::Operation),
            27 => Some(Self::Particle),
            28 => Some(Self::Angle),
            29 => Some(Self::Rotation),
            30 => Some(Self::ScoreboardSlot),
            31 => Some(Self::ScoreHolder),
            32 => Some(Self::Swizzle),
            33 => Some(Self::Team),
            34 => Some(Self::ItemSlot),
            35 => Some(Self::ItemSlots),
            36 => Some(Self::ResourceLocation),
            37 => Some(Self::Function),
            38 => Some(Self::EntityAnchor),
            39 => Some(Self::IntRange),
            40 => Some(Self::FloatRange),
            41 => Some(Self::Dimension),
            42 => Some(Self::Gamemode),
            43 => Some(Self::Time),
            44 => Some(Self::ResourceOrTag),
            45 => Some(Self::ResourceOrTagKey),
            46 => Some(Self::Resource),
            47 => Some(Self::ResourceKey),
            48 => Some(Self::ResourceSelector),
            49 => Some(Self::TemplateMirror),
            50 => Some(Self::TemplateRotation),
            51 => Some(Self::Heightmap),
            52 => Some(Self::LootTable),
            53 => Some(Self::LootPredicate),
            54 => Some(Self::LootModifier),
            55 => Some(Self::Dialog),
            56 => Some(Self::Uuid),
            _ => None,
        }
    }

    pub fn to_id(self) -> i32 {
        self as i32
    }
}

/// Suggestion type for command arguments
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/SuggestionType.java
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuggestionType {
    AskServer,
    AvailableSounds,
    SummonableEntities,
    /// Custom/unknown suggestion type
    Custom(String),
}

impl SuggestionType {
    pub fn from_resource_location(location: &str) -> Self {
        match location {
            "minecraft:ask_server" | "ask_server" => Self::AskServer,
            "minecraft:available_sounds" | "available_sounds" => Self::AvailableSounds,
            "minecraft:summonable_entities" | "summonable_entities" => Self::SummonableEntities,
            _ => Self::Custom(location.to_string()),
        }
    }

    pub fn to_resource_location(&self) -> String {
        match self {
            Self::AskServer => "minecraft:ask_server".to_string(),
            Self::AvailableSounds => "minecraft:available_sounds".to_string(),
            Self::SummonableEntities => "minecraft:summonable_entities".to_string(),
            Self::Custom(s) => s.clone(),
        }
    }
}

/// String parsing mode
///
/// Ported from: org/geysermc/mcprotocollib/protocol/data/game/command/properties/StringProperties.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum StringParserType {
    #[default]
    SingleWord = 0,
    QuotablePhrase = 1,
    GreedyPhrase = 2,
}

impl StringParserType {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::SingleWord),
            1 => Some(Self::QuotablePhrase),
            2 => Some(Self::GreedyPhrase),
            _ => None,
        }
    }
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
    /// Integer range properties
    Integer { min: i32, max: i32 },
    /// Long range properties
    Long { min: i64, max: i64 },
    /// String parsing properties
    String(StringParserType),
    /// Entity selector properties
    Entity {
        single_target: bool,
        players_only: bool,
    },
    /// Score holder properties
    ScoreHolder { allow_multiple: bool },
    /// Time properties
    Time { min: i32 },
    /// Resource/registry properties
    Resource { registry_key: String },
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
    fn test_command_type_from_id() {
        assert_eq!(CommandType::from_id(0), CommandType::Root);
        assert_eq!(CommandType::from_id(1), CommandType::Literal);
        assert_eq!(CommandType::from_id(2), CommandType::Argument);
        assert_eq!(CommandType::from_id(255), CommandType::Root);
    }

    #[test]
    fn test_command_parser_roundtrip() {
        for id in 0..=56 {
            if let Some(parser) = CommandParser::from_id(id) {
                assert_eq!(parser.to_id(), id);
            }
        }
    }

    #[test]
    fn test_suggestion_type_from_resource_location() {
        assert_eq!(
            SuggestionType::from_resource_location("minecraft:ask_server"),
            SuggestionType::AskServer
        );
        assert_eq!(
            SuggestionType::from_resource_location("ask_server"),
            SuggestionType::AskServer
        );
        assert_eq!(
            SuggestionType::from_resource_location("custom:test"),
            SuggestionType::Custom("custom:test".to_string())
        );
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
