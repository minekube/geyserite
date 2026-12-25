//! Java commands translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCommandsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCommandsTranslator.java
//!
//! Converts Java's Brigadier command tree to Bedrock's AvailableCommandsPacket.

use std::cell::OnceCell;
use std::collections::HashSet;

use bedrock_protocol_rs::packet::{
    AvailableCommandsPacket, CommandData, CommandEnumConstraint, CommandEnumData, CommandFlag,
    CommandOverloadData, CommandParamData, CommandPermissionLevel,
};

use geyserite_api::event::java::{CommandInfo, ServerDefineCommandsEvent};
use geyserite_api::EventBus;
use geyserite_protocol_java::data::{
    AttributeType, CommandNode, CommandParser, CommandProperties,
};
use geyserite_protocol_java::packets::ClientboundCommandsPacket;

use crate::registry::java::Keys;
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::Geyser;
use crate::util::entity_utils::EntityUtils;

/// `NamedTextColor.NAMES`
const VALID_COLORS: [&str; 16] = [
    "black",
    "dark_blue",
    "dark_green",
    "dark_aqua",
    "dark_red",
    "dark_purple",
    "gold",
    "gray",
    "dark_gray",
    "blue",
    "green",
    "aqua",
    "red",
    "light_purple",
    "yellow",
    "white",
];

/// Ids of `CommandParam` in the TypeMap of `Bedrock_v975`.
pub(crate) mod param {
    pub const INT: i32 = 1;
    pub const FLOAT: i32 = 3;
    pub const OPERATOR: i32 = 6;
    pub const TARGET: i32 = 8;
    pub const FILE_PATH: i32 = 17;
    pub const STRING: i32 = 56;
    pub const BLOCK_POSITION: i32 = 64;
    pub const POSITION: i32 = 65;
    pub const MESSAGE: i32 = 67;
    pub const TEXT: i32 = 70;
    pub const JSON: i32 = 74;
}

/// Translator for Java commands packets
pub struct JavaCommandsTranslator;

impl PacketTranslator<ClientboundCommandsPacket> for JavaCommandsTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundCommandsPacket) {
        if !session.command_suggestions_enabled() {
            tracing::debug!("Not sending translated command suggestions as they are disabled.");
            // Send a mostly empty packet so Bedrock doesn't override /help with its own, built-in
            // help command.
            session.send_packet(&AvailableCommandsPacket::with_commands(vec![
                fake_help_command(),
            ]));
            return;
        }

        let nodes = &packet.nodes;
        // Get the first node, it should be a root node
        let Some(root) = node_at(nodes, packet.first_node_index) else {
            tracing::warn!("Invalid root node index: {}", packet.first_node_index);
            return;
        };

        let context = CommandBuilderContext::new(session);
        // Players only get in after the commands are there
        let registry = Geyser::try_instance().and_then(Geyser::command_registry);
        let mut known_aliases = HashSet::new();
        let mut known_commands = Vec::new();
        let mut restricted_commands = Vec::new();
        let mut commands = Vec::new();

        for node in root.child_indices.iter().filter_map(|&i| node_at(nodes, i)) {
            // Make sure we don't have duplicated commands (happens if there is more than 1 root node)
            let name = node.get_name().to_lowercase();
            if !known_aliases.insert(name.clone()) {
                continue;
            }

            known_commands.push(name.clone());
            if node.allows_restricted {
                restricted_commands.push(name.clone());
            }

            let Ok(overloads) = overloads(&context, node, nodes) else {
                tracing::error!("The commands of the server are nested too deeply, or contain themselves");
                return;
            };
            add_command(
                &mut commands,
                BedrockCommandInfo {
                    description: registry.map_or_else(String::new, |registry| registry.description(&name, &session.locale())),
                    overloads,
                    names: vec![name],
                },
            );
        }

        session.set_known_commands(known_commands);
        session.set_restricted_commands(restricted_commands);

        if let (Some(geyser), Some(connection)) = (Geyser::try_instance(), session.get_arc()) {
            let infos = commands.iter().map(BedrockCommandInfo::info).collect();
            let mut event = ServerDefineCommandsEvent::new(Box::new(SessionConnection::new(connection)), infos);
            geyser.event_bus().fire(&mut event);
            if event.is_cancelled() {
                return;
            }
            keep_commands(&mut commands, event.commands());
        }

        let mut command_data: Vec<CommandData> =
            commands.into_iter().map(BedrockCommandInfo::build).collect();
        add_help_first(&mut command_data);

        if let Some(registry) = registry {
            registry.export(session, &mut command_data, &mut known_aliases);
        }

        tracing::debug!("Sending command packet of {} commands", command_data.len());
        session.send_packet(&AvailableCommandsPacket::with_commands(command_data));
    }
}

fn node_at(nodes: &[CommandNode], index: i32) -> Option<&CommandNode> {
    usize::try_from(index).ok().and_then(|index| nodes.get(index))
}

/// Commands that take the same parameters are sent as one command with aliases.
///
/// Ported from: `JavaCommandsTranslator.BedrockCommandInfo` and its `PARAM_STRATEGY`.
struct BedrockCommandInfo {
    names: Vec<String>,
    description: String,
    overloads: Vec<CommandOverloadData>,
}

impl BedrockCommandInfo {
    fn info(&self) -> CommandInfo {
        CommandInfo { name: self.names[0].clone(), description: self.description.clone() }
    }

    fn is_help(&self) -> bool {
        self.names.iter().any(|name| name == "help")
    }

    /// Merging help causes Bedrock to fall back to its own help command.
    /// <https://github.com/GeyserMC/Geyser/issues/2573>
    fn can_be_merged_with(&self, other: &Self) -> bool {
        self.is_help() == other.is_help()
            && self.description == other.description
            && self.overloads == other.overloads
    }

    fn build(self) -> CommandData {
        let name = self.names[0].clone();
        CommandData {
            description: truncate_description(&self.description),
            flags: not_cheat(),
            permission: CommandPermissionLevel::Any,
            aliases: Some(aliases(&name, &self.names)),
            subcommands: Vec::new(),
            overloads: self.overloads,
            name,
        }
    }
}

fn add_command(commands: &mut Vec<BedrockCommandInfo>, command: BedrockCommandInfo) {
    match commands.iter_mut().find(|known| known.can_be_merged_with(&command)) {
        Some(known) => known.names.extend(command.names),
        None => commands.push(command),
    }
}

/// Removes what an extension removed
fn keep_commands(commands: &mut Vec<BedrockCommandInfo>, kept: &[CommandInfo]) {
    commands.retain(|command| kept.iter().any(|kept| kept.name == command.names[0]));
}

/// The command flags, set to NOT_CHEAT so known commands can be used while achievements are enabled.
pub(crate) fn not_cheat() -> HashSet<CommandFlag> {
    HashSet::from([CommandFlag::NotCheat])
}

pub(crate) fn aliases(command: &str, names: &[String]) -> CommandEnumData {
    CommandEnumData {
        name: format!("{command}Aliases"),
        values: names
            .iter()
            .map(|name| (name.clone(), HashSet::from([CommandEnumConstraint::AllowAliases])))
            .collect(),
        is_soft: false,
    }
}

/// Ported from: `JavaCommandsTranslator.createFakeHelpCommand()`.
fn fake_help_command() -> CommandData {
    BedrockCommandInfo {
        names: vec!["help".to_string()],
        description: String::new(),
        overloads: Vec::new(),
    }
    .build()
}

/// The client only shows the parameters of the commands that come after help. The order of Java's
/// hash map is random, so there it depends on the names of the commands which ones are missing.
fn add_help_first(commands: &mut Vec<CommandData>) {
    // https://github.com/GeyserMC/Geyser/issues/2573 if Brigadier does not send the help command.
    let help = match commands.iter().position(|command| command.name == "help") {
        Some(index) => commands.remove(index),
        None => fake_help_command(),
    };
    commands.insert(0, help);
}

/// Real commands have far fewer parameters. The stack would overflow without a limit, because a
/// server can send a command that contains itself. Java doesn't send any commands to the client
/// then, either.
const MAX_DEPTH: usize = 200;

#[derive(Debug, PartialEq, Eq)]
struct TooDeep;

/// The depth of what a parameter contains
fn deeper(depth: usize) -> Result<usize, TooDeep> {
    if depth < MAX_DEPTH { Ok(depth + 1) } else { Err(TooDeep) }
}

/// Every way to use a command.
///
/// Ported from: `JavaCommandsTranslator.getParams(GeyserSession, CommandNode, CommandNode[])`.
fn overloads(
    context: &CommandBuilderContext,
    node: &CommandNode,
    nodes: &[CommandNode],
) -> Result<Vec<CommandOverloadData>, TooDeep> {
    // Check if the command is an alias and redirect it
    let node = node.redirect_index.and_then(|index| node_at(nodes, index)).unwrap_or(node);
    let overloads = ParamInfo::children_of(context, node, None, nodes, 0)?
        .iter()
        .flat_map(ParamInfo::tree)
        .map(|parameters| CommandOverloadData { chaining: false, parameters })
        .collect();
    Ok(overloads)
}

/// What Bedrock shows for a Java argument.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ParamKind {
    Type(i32),
    /// Values of an enum named after the argument type
    Values(Vec<String>),
    Enum(CommandEnumData),
}

/// Stores command completions so we don't have to rebuild the same values multiple times.
///
/// Ported from: `JavaCommandsTranslator.CommandBuilderContext`.
struct CommandBuilderContext<'a> {
    session: Option<&'a GeyserSession>,
    blocks: OnceCell<Vec<String>>,
    items: OnceCell<Vec<String>>,
    entity_types: OnceCell<Vec<String>>,
    enchantments: OnceCell<Vec<String>>,
    teams: OnceCell<Vec<String>>,
}

impl<'a> CommandBuilderContext<'a> {
    fn new(session: impl Into<Option<&'a GeyserSession>>) -> Self {
        Self {
            session: session.into(),
            blocks: OnceCell::new(),
            items: OnceCell::new(),
            entity_types: OnceCell::new(),
            enchantments: OnceCell::new(),
            teams: OnceCell::new(),
        }
    }

    fn cached(
        &self,
        cell: &OnceCell<Vec<String>>,
        load: impl FnOnce(&GeyserSession) -> Vec<String>,
    ) -> Vec<String> {
        cell.get_or_init(|| self.session.map(load).unwrap_or_default()).clone()
    }

    /// The names of everything in a registry
    fn names(&self, cell: &OnceCell<Vec<String>>, registry: &str) -> ParamKind {
        ParamKind::Values(self.cached(cell, |session| {
            let registries = session.java_registries();
            registries.keys(registry).into_iter().flat_map(Keys::keys).map(str::to_string).collect()
        }))
    }

    /// Ported from: `JavaCommandsTranslator.mapCommandType(CommandBuilderContext, CommandNode)`.
    fn kind(&self, parser: CommandParser, properties: &CommandProperties) -> ParamKind {
        let strings = |values: &[&str]| ParamKind::Values(values.iter().map(ToString::to_string).collect());
        match parser {
            CommandParser::Float | CommandParser::Rotation | CommandParser::Double => {
                ParamKind::Type(param::FLOAT)
            }
            CommandParser::Integer | CommandParser::Long => ParamKind::Type(param::INT),
            CommandParser::Entity | CommandParser::GameProfile => ParamKind::Type(param::TARGET),
            CommandParser::BlockPos => ParamKind::Type(param::BLOCK_POSITION),
            CommandParser::ColumnPos | CommandParser::Vec3 => ParamKind::Type(param::POSITION),
            CommandParser::Message => ParamKind::Type(param::MESSAGE),
            CommandParser::NbtCompoundTag | CommandParser::NbtTag | CommandParser::NbtPath => {
                ParamKind::Type(param::JSON)
            }
            CommandParser::ResourceLocation | CommandParser::Function => {
                ParamKind::Type(param::FILE_PATH)
            }
            CommandParser::Bool => strings(&["true", "false"]),
            CommandParser::Operation => ParamKind::Type(param::OPERATOR),
            CommandParser::BlockState => self.names(&self.blocks, "minecraft:block"),
            CommandParser::ItemStack => self.names(&self.items, "minecraft:item"),
            CommandParser::TeamColor => strings(&VALID_COLORS),
            CommandParser::ScoreboardSlot => ParamKind::Values(
                ["list", "sidebar", "belowName"]
                    .iter()
                    .map(ToString::to_string)
                    .chain(VALID_COLORS.iter().map(|color| format!("sidebar.team.{color}")))
                    .collect(),
            ),
            CommandParser::Resource | CommandParser::ResourceOrTag => match properties {
                CommandProperties::Resource { registry_key } => self.resource(registry_key),
                _ => ParamKind::Type(param::STRING),
            },
            CommandParser::Dimension => {
                ParamKind::Values(self.session.map(GeyserSession::levels).unwrap_or_default())
            }
            // Note: as of Java 1.19.3, objectives are currently parsed from the server
            CommandParser::Team => ParamKind::Enum(CommandEnumData::soft_enum(
                "Geyser_Teams",
                self.cached(&self.teams, |session| session.scoreboard().team_names()),
            )),
            _ => ParamKind::Type(param::STRING),
        }
    }

    /// Ported from: `JavaCommandsTranslator.handleResource(CommandBuilderContext, Key, boolean)`.
    ///
    /// Biomes stay a string: `WorldManager.getBiomeIdentifiers` knows none in standalone.
    fn resource(&self, registry: &str) -> ParamKind {
        match registry {
            "minecraft:attribute" => ParamKind::Values(
                (0..)
                    .map_while(AttributeType::from_id)
                    .map(|attribute| attribute.identifier().to_string())
                    .collect(),
            ),
            "minecraft:enchantment" => self.names(&self.enchantments, registry),
            "minecraft:entity_type" => self.names(&self.entity_types, registry),
            "minecraft:mob_effect" => ParamKind::Values(EntityUtils::get_all_effect_identifiers()),
            _ => ParamKind::Type(param::STRING),
        }
    }
}

/// The name of the enum an argument is shown with.
///
/// Mitigates <https://github.com/GeyserMC/Geyser/issues/3411>. Not a perfect solution.
///
/// Ported from: `ParamInfo.getEnumDataName(CommandNode)`, lower-cased as its only caller does.
fn enum_name(parser: CommandParser, properties: &CommandProperties) -> String {
    if let CommandProperties::Resource { registry_key } = properties {
        return registry_key.split_once(':').map_or(registry_key.as_str(), |(_, value)| value).to_lowercase();
    }
    match parser {
        CommandParser::Bool => "bool",
        CommandParser::BlockState => "block_state",
        CommandParser::ItemStack => "item_stack",
        CommandParser::TeamColor => "team_color",
        CommandParser::ScoreboardSlot => "scoreboard_slot",
        CommandParser::Dimension => "dimension",
        _ => unreachable!("{parser:?} is not shown as an enum"),
    }
    .to_string()
}

/// A parameter and everything that may follow it.
///
/// Ported from: `JavaCommandsTranslator.ParamInfo`.
struct ParamInfo<'a> {
    node: &'a CommandNode,
    data: CommandParamData,
    children: Vec<ParamInfo<'a>>,
}

impl<'a> ParamInfo<'a> {
    /// Ported from: `ParamInfo.buildChildren(CommandBuilderContext, CommandNode[])`.
    fn children_of(
        context: &CommandBuilderContext,
        parent: &CommandNode,
        parent_data: Option<&CommandParamData>,
        nodes: &'a [CommandNode],
        depth: usize,
    ) -> Result<Vec<Self>, TooDeep> {
        let mut children: Vec<Self> = Vec::new();
        // `executable` means a node "constitutes a valid command."
        // Therefore, any children of the parameter must simply be optional.
        let optional = parent.executable;

        for node in parent.child_indices.iter().filter_map(|&index| node_at(nodes, index)) {
            if std::ptr::eq(node, parent) {
                // An argument may have itself as a child
                continue;
            }
            let name = node.get_name().to_string();

            let Some(parser) = node.parser else {
                // Literals that go on the same way are values of one enum, others get an overload
                // of their own
                let mut known = None;
                for child in &mut children {
                    if is_compatible(nodes, child.node, node, depth)? {
                        known = Some(child);
                        break;
                    }
                }
                if let Some(known) = known {
                    known.data.optional = optional;
                    if let Some(values) = &mut known.data.enum_data {
                        values.values.insert(name, HashSet::new());
                    }
                } else {
                    children.push(Self {
                        node,
                        data: CommandParamData {
                            enum_data: Some(CommandEnumData::hard_enum(name.clone(), vec![name.clone()])),
                            name,
                            optional,
                            ..Default::default()
                        },
                        children: Vec::new(),
                    });
                }
                continue;
            };

            let mut data = CommandParamData { name, optional, ..Default::default() };
            match context.kind(parser, &node.properties) {
                ParamKind::Enum(values) => data.enum_data = Some(values),
                ParamKind::Values(values) => {
                    data.enum_data = Some(CommandEnumData::hard_enum(
                        enum_name(parser, &node.properties),
                        values,
                    ));
                }
                ParamKind::Type(param_type) => {
                    data.param_type = param_type;
                    // Bedrock throws a fit if an optional message comes after a string or target
                    // Example vanilla commands: ban-ip, ban, and kick
                    if param_type == param::MESSAGE
                        && parent_data.is_some_and(|parent| {
                            parent.enum_data.is_none()
                                && matches!(parent.param_type, param::STRING | param::TARGET)
                        })
                    {
                        data.optional = false;
                    }
                }
            }
            children.push(Self { node, data, children: Vec::new() });
        }

        for child in &mut children {
            child.children = Self::children_of(context, child.node, Some(&child.data), nodes, deeper(depth)?)?;
        }
        Ok(children)
    }

    /// The parameters of every way through this node.
    ///
    /// Ported from: `ParamInfo.getTree()`.
    fn tree(&self) -> Vec<Vec<CommandParamData>> {
        if self.children.is_empty() {
            return vec![vec![self.data.clone()]];
        }
        self.children
            .iter()
            .flat_map(Self::tree)
            .map(|rest| std::iter::once(self.data.clone()).chain(rest).collect())
            .collect()
    }
}

/// Whether two nodes can be shown as one overload.
///
/// `gamerule doDaylightCycle true` and `gamerule announceAdvancements false` can, because both
/// take a boolean. `gamerule randomTickSpeed 3` takes a number and gets an overload of its own.
///
/// Ported from: `ParamInfo.isCompatible(CommandNode[], CommandNode, CommandNode)`.
fn is_compatible(
    nodes: &[CommandNode],
    a: &CommandNode,
    b: &CommandNode,
    depth: usize,
) -> Result<bool, TooDeep> {
    if std::ptr::eq(a, b) {
        return Ok(true);
    }
    if a.parser != b.parser || a.child_indices.len() != b.child_indices.len() {
        return Ok(false);
    }
    let depth = deeper(depth)?;
    let children = |node: &CommandNode| -> Vec<&CommandNode> {
        node.child_indices.iter().filter_map(|&index| node_at(nodes, index)).collect()
    };
    let of_b = children(b);
    for a in children(a) {
        let mut has_compatible = false;
        for b in &of_b {
            if is_compatible(nodes, a, b, depth)? {
                has_compatible = true;
                break;
            }
        }
        if !has_compatible {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Since 1.21.130, the maximum description length is 1000 characters. As issues are still
/// experienced at that length, descriptions are truncated at 950 characters.
const MAX_DESCRIPTION_LENGTH: usize = 950;

/// The command suggestion list is illegible if a description contains line breaks or is too long.
fn truncate_description(description: &str) -> String {
    let line = description.split('\n').next().unwrap_or_default();
    if line.chars().count() <= MAX_DESCRIPTION_LENGTH {
        return line.to_string();
    }
    line.chars().take(MAX_DESCRIPTION_LENGTH - 3).chain("...".chars()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn literal(name: &str, children: &[i32]) -> CommandNode {
        CommandNode { child_indices: children.to_vec(), ..CommandNode::literal(name) }
    }

    fn argument(name: &str, parser: CommandParser, children: &[i32]) -> CommandNode {
        CommandNode { child_indices: children.to_vec(), ..CommandNode::argument(name, parser) }
    }

    fn overloads_of(nodes: &[CommandNode]) -> Vec<CommandOverloadData> {
        overloads(&CommandBuilderContext::new(None), &nodes[0], nodes).unwrap()
    }

    fn values(parameter: &CommandParamData) -> Vec<&str> {
        parameter.enum_data.iter().flat_map(|data| data.values.keys().map(String::as_str)).collect()
    }

    #[test]
    fn help_is_the_first_command() {
        let command = |name: &str| BedrockCommandInfo {
            names: vec![name.to_string()],
            description: String::new(),
            overloads: Vec::new(),
        }
        .build();
        let names = |mut commands: Vec<CommandData>| -> Vec<String> {
            add_help_first(&mut commands);
            commands.into_iter().map(|command| command.name).collect()
        };
        assert_eq!(names(["give", "help", "time"].map(command).into()), ["help", "give", "time"]);
        assert_eq!(names(["give"].map(command).into()), ["help", "give"], "Brigadier may send none");
    }

    #[tokio::test]
    async fn every_block_item_and_entity_has_a_suggestion() {
        let session = GeyserSession::for_test().await;
        let context = CommandBuilderContext::new(&session);
        let resource = |name: &str| CommandProperties::Resource { registry_key: name.to_string() };
        for (parser, properties, names) in [
            (CommandParser::BlockState, CommandProperties::None, ["poplar_log", "stone"]),
            (CommandParser::ItemStack, CommandProperties::None, ["diamond_sword", "poplar_boat"]),
            (CommandParser::Resource, resource("minecraft:entity_type"), ["text_display", "poplar_boat"]),
        ] {
            let ParamKind::Values(values) = context.kind(parser, &properties) else { panic!("{parser:?} has no names") };
            assert!(values.len() > 150, "{}", values.len());
            for name in names {
                assert!(values.contains(&format!("minecraft:{name}")), "{name}");
            }
        }
    }

    /// The example in the documentation of Java's `ParamInfo.isCompatible`.
    #[test]
    fn literals_that_go_on_the_same_way_share_an_overload() {
        let nodes = [
            literal("gamerule", &[1, 2, 3]),
            literal("announceAdvancements", &[4]),
            literal("doDaylightCycle", &[4]),
            literal("randomTickSpeed", &[5]),
            argument("value", CommandParser::Bool, &[]),
            argument("value", CommandParser::Integer, &[]),
        ];
        let overloads = overloads_of(&nodes);

        assert_eq!(overloads.len(), 2);
        assert_eq!(values(&overloads[0].parameters[0]), ["announceAdvancements", "doDaylightCycle"]);
        assert_eq!(values(&overloads[0].parameters[1]), ["true", "false"]);
        assert_eq!(overloads[0].parameters[1].enum_data.as_ref().unwrap().name, "bool");
        assert_eq!(values(&overloads[1].parameters[0]), ["randomTickSpeed"]);
        assert_eq!(overloads[1].parameters[1].param_type, param::INT);
    }

    #[test]
    fn an_alias_takes_the_parameters_of_its_command() {
        let nodes = [
            CommandNode { redirect_index: Some(1), ..CommandNode::literal("tell") },
            literal("msg", &[2]),
            argument("targets", CommandParser::Entity, &[3]),
            argument("message", CommandParser::Message, &[]),
        ];
        let overloads = overloads_of(&nodes);

        assert_eq!(overloads.len(), 1);
        assert_eq!(overloads[0].parameters[0].param_type, param::TARGET);
        assert_eq!(overloads[0].parameters[1].param_type, param::MESSAGE);
    }

    #[test]
    fn parameters_after_a_complete_command_are_optional_except_a_message() {
        let mut nodes = [
            literal("kick", &[1]),
            argument("targets", CommandParser::Entity, &[2, 3]),
            argument("reason", CommandParser::Message, &[]),
            argument("count", CommandParser::Integer, &[]),
        ];
        nodes[1].executable = true;
        let overloads = overloads_of(&nodes);

        assert!(!overloads[0].parameters[0].optional);
        assert!(!overloads[0].parameters[1].optional, "an optional message after a target");
        assert!(overloads[1].parameters[1].optional);
    }

    #[test]
    fn commands_with_the_same_parameters_become_aliases() {
        let command = |name: &str, overloads: Vec<CommandOverloadData>| BedrockCommandInfo {
            names: vec![name.to_string()],
            description: String::new(),
            overloads,
        };
        let mut commands = Vec::new();
        add_command(&mut commands, command("msg", Vec::new()));
        add_command(&mut commands, command("help", Vec::new()));
        add_command(&mut commands, command("tell", Vec::new()));
        add_command(&mut commands, command("me", vec![CommandOverloadData::default()]));

        let names: Vec<_> = commands.iter().map(|command| command.names.join(" ")).collect();
        assert_eq!(names, ["msg tell", "help", "me"]);
        let data = commands.remove(0).build();
        assert_eq!(data.flags, not_cheat());
        assert_eq!(data.aliases.unwrap().name, "msgAliases");
    }

    #[test]
    fn commands_that_contain_themselves_are_no_endless_loop() {
        let check = |nodes: &[CommandNode]| overloads(&CommandBuilderContext::new(None), &nodes[0], nodes).err();
        // A parameter that contains itself directly is fine
        assert_eq!(check(&[literal("a", &[1]), argument("b", CommandParser::Integer, &[1])]), None);
        assert_eq!(
            check(&[
                literal("a", &[1]),
                argument("b", CommandParser::Integer, &[2]),
                argument("c", CommandParser::Integer, &[1]),
            ]),
            Some(TooDeep)
        );
        // Both have to be compared forever to know whether they are the same
        assert_eq!(
            check(&[literal("a", &[1, 2]), literal("b", &[3]), literal("c", &[4]), literal("d", &[1]), literal("e", &[2])]),
            Some(TooDeep)
        );
        let mut long: Vec<_> = (1..100_000).map(|next| literal("a", &[next])).collect();
        long.push(literal("a", &[]));
        assert_eq!(check(&long), Some(TooDeep));
    }

    #[test]
    fn extensions_remove_commands_with_their_aliases() {
        let command = |names: &[&str]| BedrockCommandInfo {
            names: names.iter().map(ToString::to_string).collect(),
            description: "for tests".to_string(),
            overloads: Vec::new(),
        };
        let mut commands = vec![command(&["msg", "tell"]), command(&["me"])];
        let kept = [commands[1].info()];
        assert_eq!((kept[0].name.as_str(), kept[0].description.as_str()), ("me", "for tests"));
        keep_commands(&mut commands, &kept);
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].names, ["me"]);
    }

    #[test]
    fn test_truncate_description() {
        assert_eq!(truncate_description("Hello"), "Hello");
        assert_eq!(truncate_description("Line 1\nLine 2"), "Line 1");

        let truncated = truncate_description(&"ä".repeat(1000));
        assert_eq!(truncated.chars().count(), MAX_DESCRIPTION_LENGTH);
        assert!(truncated.ends_with("..."));
        assert_eq!(truncate_description(&"ä".repeat(950)), "ä".repeat(950));
    }
}
