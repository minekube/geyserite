//! Java commands translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCommandsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCommandsTranslator.java
//!
//! Handles the server command tree sent during configuration phase.
//! Converts Java Brigadier command format to Bedrock's AvailableCommandsPacket.

use std::collections::{HashMap, HashSet};

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Command parser type from Java
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandParser {
    /// Boolean argument
    Bool,
    /// Float argument
    Float,
    /// Double argument
    Double,
    /// Integer argument
    Integer,
    /// Long argument
    Long,
    /// String argument
    String,
    /// Entity selector
    Entity,
    /// Game profile (player name/UUID)
    GameProfile,
    /// Block position
    BlockPos,
    /// Column position (x, z)
    ColumnPos,
    /// Vec3 position
    Vec3,
    /// Rotation (pitch/yaw)
    Rotation,
    /// Message (rest of command)
    Message,
    /// NBT compound tag
    NbtCompoundTag,
    /// NBT tag
    NbtTag,
    /// NBT path
    NbtPath,
    /// Resource location
    ResourceLocation,
    /// Function
    Function,
    /// Block state
    BlockState,
    /// Item stack
    ItemStack,
    /// Color name
    Color,
    /// Scoreboard slot
    ScoreboardSlot,
    /// Resource
    Resource,
    /// Resource or tag
    ResourceOrTag,
    /// Dimension
    Dimension,
    /// Team
    Team,
    /// Objective
    Objective,
    /// Operation (>=, ==, etc.)
    Operation,
    /// Component (JSON text)
    Component,
    /// Style (text style)
    Style,
    /// Time duration
    Time,
    /// Particle type
    Particle,
    /// Angle
    Angle,
    /// UUID
    Uuid,
    /// Height map
    HeightMap,
    /// Template mirror
    TemplateMirror,
    /// Template rotation
    TemplateRotation,
    /// Range
    Range,
}

/// A command node from the Java server
#[derive(Debug, Clone)]
pub struct CommandNode {
    /// Node flags
    pub flags: u8,
    /// Child indices
    pub children: Vec<i32>,
    /// Redirect index (for aliases)
    pub redirect: Option<i32>,
    /// Node name (for literals and arguments)
    pub name: Option<String>,
    /// Parser type (for arguments)
    pub parser: Option<CommandParser>,
    /// Parser properties
    pub properties: Option<CommandProperties>,
    /// Suggestions type
    pub suggestions_type: Option<String>,
}

/// Parser-specific properties
#[derive(Debug, Clone)]
pub enum CommandProperties {
    /// Double min/max
    Double { min: f64, max: f64 },
    /// Float min/max
    Float { min: f32, max: f32 },
    /// Integer min/max
    Integer { min: i32, max: i32 },
    /// Long min/max
    Long { min: i64, max: i64 },
    /// String type (word, quotable, greedy)
    String { string_type: StringType },
    /// Entity selector flags
    Entity {
        single_entity: bool,
        players_only: bool,
    },
    /// Resource registry key
    Resource { registry: String },
    /// Resource or tag registry key
    ResourceOrTag { registry: String },
}

/// String parser types
#[derive(Debug, Clone, Copy)]
pub enum StringType {
    /// Single word
    SingleWord,
    /// Quotable phrase
    QuotablePhrase,
    /// Greedy phrase (rest of input)
    GreedyPhrase,
}

impl CommandNode {
    /// Check if this node is a root node
    pub fn is_root(&self) -> bool {
        (self.flags & 0x03) == 0
    }

    /// Check if this node is a literal
    pub fn is_literal(&self) -> bool {
        (self.flags & 0x03) == 1
    }

    /// Check if this node is an argument
    pub fn is_argument(&self) -> bool {
        (self.flags & 0x03) == 2
    }

    /// Check if this node is executable
    pub fn is_executable(&self) -> bool {
        (self.flags & 0x04) != 0
    }

    /// Check if this node allows restricted access
    pub fn is_allows_restricted(&self) -> bool {
        (self.flags & 0x08) != 0
    }
}

/// Java commands packet
#[derive(Debug, Clone)]
pub struct ClientboundCommandsPacket {
    /// All command nodes
    pub nodes: Vec<CommandNode>,
    /// Root node index
    pub root_index: i32,
}

/// Translator for Java commands packets
pub struct JavaCommandsTranslator;

impl PacketTranslator<ClientboundCommandsPacket> for JavaCommandsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCommandsPacket) {
        use bedrockrs_proto::v786::enums::CommandPermissionLevel;
        use bedrockrs_proto::v786::packets::{
            AvailableCommandsPacket, CommandsEntry, OverloadsEntry, ParameterDataEntry,
        };
        use bedrockrs_proto::v786::GamePackets;

        // Check if command suggestions are disabled
        // TODO: Read from config
        let command_suggestions_enabled = true;

        if !command_suggestions_enabled {
            tracing::debug!("Not sending command suggestions as they are disabled");
            // Send empty commands packet
            let empty_packet = AvailableCommandsPacket {
                enum_values: Vec::new(),
                post_fixes: Vec::new(),
                enum_data: Vec::new(),
                chained_sub_command_data: Vec::new(),
                commands: Vec::new(),
                soft_enums: Vec::new(),
                constraints: Vec::new(),
            };
            session.queue_upstream_packet(GamePackets::AvailableCommands(empty_packet));
            return;
        }

        // Parse command nodes
        let nodes = &packet.nodes;
        if packet.root_index < 0 || packet.root_index as usize >= nodes.len() {
            tracing::warn!("Invalid root node index: {}", packet.root_index);
            return;
        }

        let root_node = &nodes[packet.root_index as usize];

        // Track known commands and aliases
        let mut known_commands = Vec::new();
        let mut known_aliases = HashSet::new();
        let mut bedrock_commands = Vec::new();

        // Process child nodes (these are the actual commands)
        for &child_idx in &root_node.children {
            if child_idx < 0 || child_idx as usize >= nodes.len() {
                continue;
            }

            let child = &nodes[child_idx as usize];
            if let Some(ref name) = child.name {
                let lower_name = name.to_lowercase();

                // Skip duplicates
                if known_aliases.contains(&lower_name) {
                    continue;
                }
                known_aliases.insert(lower_name.clone());
                known_commands.push(lower_name.clone());

                // Build Bedrock command entry
                // For now, create a simple entry with no parameters
                // Full implementation would parse the argument tree
                let command_entry = CommandsEntry {
                    name: name.clone(),
                    description: String::new(), // Java doesn't send descriptions
                    flags: 0,
                    permission_level: if child.is_allows_restricted() {
                        CommandPermissionLevel::GameDirectors
                    } else {
                        CommandPermissionLevel::Any
                    },
                    alias_enum: -1, // No aliases
                    chained_sub_command_indices: Vec::new(),
                    overloads: build_command_overloads(child, nodes),
                };
                bedrock_commands.push(command_entry);
            }
        }

        tracing::debug!(
            "Sending {} commands to Bedrock client",
            bedrock_commands.len()
        );

        // Store known commands in session
        // TODO: session.set_known_commands(known_commands);

        // Build and send AvailableCommandsPacket
        let commands_packet = AvailableCommandsPacket {
            enum_values: Vec::new(), // TODO: Populate with argument enums
            post_fixes: Vec::new(),
            enum_data: Vec::new(),
            chained_sub_command_data: Vec::new(),
            commands: bedrock_commands,
            soft_enums: Vec::new(), // TODO: Add dynamic enums like player names
            constraints: Vec::new(),
        };

        session.queue_upstream_packet(GamePackets::AvailableCommands(commands_packet));
    }
}

/// Build command overloads (parameter variations) from the command node tree
fn build_command_overloads(
    command_node: &CommandNode,
    all_nodes: &[CommandNode],
) -> Vec<bedrockrs_proto::v786::packets::OverloadsEntry> {
    use bedrockrs_proto::v786::packets::{OverloadsEntry, ParameterDataEntry};

    let mut overloads = Vec::new();

    // If the command itself is executable without arguments, add an empty overload
    if command_node.is_executable() {
        overloads.push(OverloadsEntry {
            is_chaining: false,
            parameter_data: Vec::new(),
        });
    }

    // Build overloads from children
    // Each child path represents a different way to use the command
    for &child_idx in &command_node.children {
        if child_idx < 0 || child_idx as usize >= all_nodes.len() {
            continue;
        }

        let child = &all_nodes[child_idx as usize];
        let mut params = Vec::new();

        // Build parameter list by walking the tree
        build_parameter_chain(child, all_nodes, &mut params, &mut overloads);
    }

    // Ensure at least one overload exists
    if overloads.is_empty() {
        overloads.push(OverloadsEntry {
            is_chaining: false,
            parameter_data: Vec::new(),
        });
    }

    overloads
}

/// Recursively build parameter chains for command overloads
fn build_parameter_chain(
    node: &CommandNode,
    all_nodes: &[CommandNode],
    current_params: &mut Vec<bedrockrs_proto::v786::packets::ParameterDataEntry>,
    overloads: &mut Vec<bedrockrs_proto::v786::packets::OverloadsEntry>,
) {
    use bedrockrs_proto::v786::packets::{OverloadsEntry, ParameterDataEntry};

    // Add this node's parameter if it's an argument
    if node.is_argument() {
        if let Some(ref name) = node.name {
            let parse_symbol = java_parser_to_bedrock_symbol(node.parser);

            current_params.push(ParameterDataEntry {
                name: name.clone(),
                parse_symbol,
                is_optional: !node.is_executable() && node.children.is_empty(),
                options: 0,
            });
        }
    } else if node.is_literal() {
        // Literals become string parameters with fixed values
        if let Some(ref name) = node.name {
            current_params.push(ParameterDataEntry {
                name: name.clone(),
                // Literal type in Bedrock (string enum or soft enum)
                parse_symbol: 0x100000 | 0x10, // VALID | STRING
                is_optional: false,
                options: 0,
            });
        }
    }

    // If this node is executable, save current parameter chain as an overload
    if node.is_executable() {
        overloads.push(OverloadsEntry {
            is_chaining: false,
            parameter_data: current_params.clone(),
        });
    }

    // Continue to children
    for &child_idx in &node.children {
        if child_idx < 0 || child_idx as usize >= all_nodes.len() {
            continue;
        }

        let child = &all_nodes[child_idx as usize];
        build_parameter_chain(child, all_nodes, current_params, overloads);
    }

    // Remove this node's parameter when backtracking
    if node.is_argument() || node.is_literal() {
        current_params.pop();
    }
}

/// Convert Java command parser type to Bedrock parse symbol
fn java_parser_to_bedrock_symbol(parser: Option<CommandParser>) -> u32 {
    // Bedrock parse symbols are a combination of:
    // - Type ID in lower bits
    // - Flags in upper bits (VALID=0x100000, ENUM=0x200000, POSTFIX=0x1000000)
    const VALID: u32 = 0x100000;

    match parser {
        Some(CommandParser::Bool) => VALID | 0x00,        // BOOL
        Some(CommandParser::Integer) => VALID | 0x01,     // INT
        Some(CommandParser::Float) => VALID | 0x02,       // FLOAT
        Some(CommandParser::Double) => VALID | 0x02,      // FLOAT (Bedrock doesn't distinguish)
        Some(CommandParser::String) => VALID | 0x10,      // STRING
        Some(CommandParser::Entity) => VALID | 0x06,      // TARGET
        Some(CommandParser::GameProfile) => VALID | 0x06, // TARGET
        Some(CommandParser::BlockPos) => VALID | 0x08,    // BLOCK_POSITION (INT_POSITION)
        Some(CommandParser::Vec3) => VALID | 0x07,        // POSITION (FLOAT_POSITION)
        Some(CommandParser::Message) => VALID | 0x0D,     // MESSAGE
        Some(CommandParser::NbtCompoundTag) => VALID | 0x1B, // JSON (rough equivalent)
        Some(CommandParser::BlockState) => VALID | 0x25,  // BLOCK_STATE
        Some(CommandParser::ItemStack) => VALID | 0x10,   // STRING (item names)
        Some(CommandParser::ResourceLocation) => VALID | 0x10, // STRING
        Some(CommandParser::Operation) => VALID | 0x25,   // OPERATOR
        Some(CommandParser::Component) => VALID | 0x1B,   // JSON
        Some(CommandParser::Long) => VALID | 0x01,        // INT (Bedrock doesn't have long)
        _ => VALID | 0x10,                                // Default to STRING
    }
}

impl JavaCommandsTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaCommandsTranslator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_flags() {
        let root = CommandNode {
            flags: 0x00,
            children: vec![1, 2],
            redirect: None,
            name: None,
            parser: None,
            properties: None,
            suggestions_type: None,
        };
        assert!(root.is_root());
        assert!(!root.is_literal());
        assert!(!root.is_argument());

        let literal = CommandNode {
            flags: 0x05, // literal + executable
            children: vec![],
            redirect: None,
            name: Some("test".to_string()),
            parser: None,
            properties: None,
            suggestions_type: None,
        };
        assert!(literal.is_literal());
        assert!(literal.is_executable());
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCommandsPacket {
            nodes: vec![CommandNode {
                flags: 0x00,
                children: vec![],
                redirect: None,
                name: None,
                parser: None,
                properties: None,
                suggestions_type: None,
            }],
            root_index: 0,
        };
        assert_eq!(packet.nodes.len(), 1);
    }
}
