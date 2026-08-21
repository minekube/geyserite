//! Java commands translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCommandsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCommandsTranslator.java
//!
//! Handles the server command tree sent during configuration phase.
//! Converts Java Brigadier command format to Bedrock's AvailableCommandsPacket.
//!
//! Updated in upstream 9ab2fd8e8 to truncate command descriptions:
//! - Truncate at first newline to avoid overlapping text in suggestion list
//! - Truncate to 950 chars max to comply with 1.21.130 length limits

use std::collections::HashSet;

use bedrock_protocol_rs::packet::{
    AvailableCommandsPacket, CommandData, CommandOverloadData, CommandParamData,
    CommandPermissionLevel,
};

use geyserite_protocol_java::data::{CommandNode, CommandParser, CommandType};
use geyserite_protocol_java::packets::ClientboundCommandsPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Translator for Java commands packets
pub struct JavaCommandsTranslator;

impl PacketTranslator<ClientboundCommandsPacket> for JavaCommandsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCommandsPacket) {
        // Check if command suggestions are disabled
        let command_suggestions_enabled = session.command_suggestions_enabled();

        if !command_suggestions_enabled {
            tracing::debug!("Not sending command suggestions as they are disabled");
            // Send empty commands packet
            let empty_packet = AvailableCommandsPacket::new();
            session.send_packet(&empty_packet);
            return;
        }

        // Parse command nodes
        let nodes = &packet.nodes;
        if packet.first_node_index < 0 || packet.first_node_index as usize >= nodes.len() {
            tracing::warn!("Invalid root node index: {}", packet.first_node_index);
            return;
        }

        let root_node = &nodes[packet.first_node_index as usize];

        // Track known commands and aliases
        let mut known_commands = Vec::new();
        let mut known_aliases = HashSet::new();
        let mut bedrock_commands = Vec::new();

        // Process child nodes (these are the actual commands)
        for &child_idx in &root_node.child_indices {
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
                let command_entry = CommandData {
                    name: name.clone(),
                    description: String::new(), // Java doesn't send descriptions
                    flags: HashSet::new(),
                    permission: if child.allows_restricted {
                        CommandPermissionLevel::GameDirectors
                    } else {
                        CommandPermissionLevel::Any
                    },
                    aliases: None,
                    subcommands: Vec::new(), // Java commands don't have chained subcommands
                    overloads: build_command_overloads(child, nodes),
                };
                bedrock_commands.push(command_entry);
            }
        }

        tracing::debug!(
            "Sending {} commands to Bedrock client",
            bedrock_commands.len()
        );

        // Store known commands in session for potential future use
        session.set_known_commands(known_commands.clone());

        // Store restricted commands
        let restricted: Vec<String> = nodes
            .iter()
            .filter(|n| n.allows_restricted)
            .filter_map(|n| n.name.clone())
            .map(|s| s.to_lowercase())
            .collect();
        session.set_restricted_commands(restricted);

        // Build and send AvailableCommandsPacket
        let commands_packet = AvailableCommandsPacket::with_commands(bedrock_commands);

        session.send_packet(&commands_packet);
    }
}

/// Build command overloads (parameter variations) from the command node tree
fn build_command_overloads(
    command_node: &CommandNode,
    all_nodes: &[CommandNode],
) -> Vec<CommandOverloadData> {
    let mut overloads = Vec::new();

    // If the command itself is executable without arguments, add an empty overload
    if command_node.executable {
        overloads.push(CommandOverloadData {
            chaining: false,
            parameters: Vec::new(),
        });
    }

    // Build overloads from children
    // Each child path represents a different way to use the command
    for &child_idx in &command_node.child_indices {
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
        overloads.push(CommandOverloadData {
            chaining: false,
            parameters: Vec::new(),
        });
    }

    overloads
}

/// Recursively build parameter chains for command overloads
fn build_parameter_chain(
    node: &CommandNode,
    all_nodes: &[CommandNode],
    current_params: &mut Vec<CommandParamData>,
    overloads: &mut Vec<CommandOverloadData>,
) {
    // Add this node's parameter if it's an argument
    if node.node_type == CommandType::Argument {
        if let Some(ref name) = node.name {
            let param_type = java_parser_to_bedrock_param_type(node.parser);
            let enum_data = (node.parser == Some(CommandParser::Bool)).then(|| {
                bedrock_protocol_rs::packet::CommandEnumData::hard_enum(
                    format!("{name}_boolean"),
                    vec!["true".to_string(), "false".to_string()],
                )
            });

            current_params.push(CommandParamData {
                name: name.clone(),
                optional: !node.executable && node.child_indices.is_empty(),
                enum_data,
                param_type,
                postfix: None,
                options: 0,
            });
        }
    } else if node.node_type == CommandType::Literal {
        // Literals become string parameters with fixed values
        if let Some(ref name) = node.name {
            current_params.push(CommandParamData {
                name: name.clone(),
                // Literal type in Bedrock (string type)
                param_type: 56, // STRING in the v662+ and v975 TypeMaps
                optional: false,
                enum_data: None,
                postfix: None,
                options: 0,
            });
        }
    }

    // If this node is executable, save current parameter chain as an overload
    if node.executable {
        overloads.push(CommandOverloadData {
            chaining: false,
            parameters: current_params.clone(),
        });
    }

    // Continue to children
    for &child_idx in &node.child_indices {
        if child_idx < 0 || child_idx as usize >= all_nodes.len() {
            continue;
        }

        let child = &all_nodes[child_idx as usize];
        build_parameter_chain(child, all_nodes, current_params, overloads);
    }

    // Remove this node's parameter when backtracking
    if node.node_type == CommandType::Argument || node.node_type == CommandType::Literal {
        current_params.pop();
    }
}

/// Convert Java command parser type to Bedrock param type
///
/// Note: The VALID flag (0x100000) is added by the serializer when writing
/// the param_type to the wire. We only store the base type ID here.
fn java_parser_to_bedrock_param_type(parser: Option<CommandParser>) -> i32 {
    match parser {
        // Boolean arguments use a hard enum in `build_parameter_chain`; this value is ignored.
        Some(CommandParser::Bool) => 0,
        Some(CommandParser::Integer) => 1,       // INT
        Some(CommandParser::Float) => 3,         // FLOAT
        Some(CommandParser::Double) => 3,        // FLOAT (Bedrock doesn't distinguish)
        Some(CommandParser::String) => 56,       // STRING
        Some(CommandParser::Entity) => 8,        // TARGET
        Some(CommandParser::GameProfile) => 8,   // TARGET
        Some(CommandParser::BlockPos) => 64,     // BLOCK_POSITION
        Some(CommandParser::Vec3) => 65,         // POSITION
        Some(CommandParser::Message) => 67,      // MESSAGE
        Some(CommandParser::NbtCompoundTag) => 74, // JSON
        Some(CommandParser::BlockState) => 80,   // BLOCK_STATE
        Some(CommandParser::ItemStack) => 56,    // STRING (item names)
        Some(CommandParser::ResourceLocation) => 56, // STRING
        Some(CommandParser::Operation) => 6,     // OPERATOR
        Some(CommandParser::Component) => 74,    // JSON
        Some(CommandParser::Long) => 1,          // INT (Bedrock doesn't have long)
        _ => 56,                                 // STRING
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

/// Maximum length for command descriptions (slightly under 1000 to be safe)
///
/// Since 1.21.130, the maximum description length is 1000 characters.
/// As issues are still experienced at that length, truncate at 950 characters.
const MAX_DESCRIPTION_LENGTH: usize = 950;

/// Truncate a command description for Bedrock compatibility
///
/// Added in upstream 9ab2fd8e8 to fix command suggestion display issues:
/// - Command suggestion list is illegible if description contains line breaks
/// - Since 1.21.130, the maximum description length is 1000 characters
///
/// # Arguments
/// * `description` - The original command description
///
/// # Returns
/// The truncated description safe for Bedrock display
pub fn truncate_description(description: &str) -> String {
    let mut result = description.to_string();

    // Truncate at first newline to avoid overlapping text in suggestion list
    if let Some(line_break) = result.find('\n') {
        result.truncate(line_break);
    }

    // Truncate to maximum length with ellipsis if needed
    if result.len() > MAX_DESCRIPTION_LENGTH {
        result.truncate(MAX_DESCRIPTION_LENGTH - 3);
        result.push_str("...");
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_types() {
        let root = CommandNode::root();
        assert_eq!(root.node_type, CommandType::Root);

        let literal = CommandNode::literal("test");
        assert_eq!(literal.node_type, CommandType::Literal);
        assert_eq!(literal.get_name(), "test");

        let argument = CommandNode::argument("value", CommandParser::Integer);
        assert_eq!(argument.node_type, CommandType::Argument);
        assert_eq!(argument.parser, Some(CommandParser::Integer));
    }

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundCommandsPacket {
            nodes: vec![CommandNode::root()],
            first_node_index: 0,
        };
        assert_eq!(packet.nodes.len(), 1);
    }

    #[test]
    fn test_parser_to_bedrock() {
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::Bool)), 0x00);
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::Integer)), 1);
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::Float)), 3);
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::String)), 56);
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::Entity)), 8);
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::BlockPos)), 64);
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::Vec3)), 65);
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::Message)), 67);
        assert_eq!(java_parser_to_bedrock_param_type(Some(CommandParser::Operation)), 6);
        assert_eq!(java_parser_to_bedrock_param_type(None), 56);
    }

    #[test]
    fn boolean_argument_becomes_hard_enum() {
        let mut argument = CommandNode::argument("value", CommandParser::Bool);
        argument.executable = true;
        let nodes = vec![argument.clone()];
        let mut parameters = Vec::new();
        let mut overloads = Vec::new();

        build_parameter_chain(&argument, &nodes, &mut parameters, &mut overloads);

        let parameter = &overloads[0].parameters[0];
        assert_eq!(parameter.param_type, 0);
        let enum_data = parameter.enum_data.as_ref().expect("boolean enum");
        assert_eq!(enum_data.name, "value_boolean");
        assert_eq!(enum_data.values.len(), 2);
        assert!(enum_data.values.contains_key("true"));
        assert!(enum_data.values.contains_key("false"));
        assert!(!enum_data.is_soft);
    }

    #[test]
    fn test_truncate_description() {
        // Short description unchanged
        assert_eq!(truncate_description("Hello"), "Hello");

        // Truncate at newline
        assert_eq!(truncate_description("Line 1\nLine 2"), "Line 1");
        assert_eq!(truncate_description("First\nSecond\nThird"), "First");

        // Long description gets truncated with ellipsis
        let long_desc = "a".repeat(1000);
        let truncated = truncate_description(&long_desc);
        assert!(truncated.len() <= MAX_DESCRIPTION_LENGTH);
        assert!(truncated.ends_with("..."));

        // Newline takes priority over length truncation
        let mut long_with_newline = "a".repeat(500);
        long_with_newline.push('\n');
        long_with_newline.push_str(&"b".repeat(500));
        let result = truncate_description(&long_with_newline);
        assert_eq!(result, "a".repeat(500));
    }
}
