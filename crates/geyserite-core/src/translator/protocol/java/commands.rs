//! Java commands translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaCommandsTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaCommandsTranslator.java
//!
//! Converts Java's Brigadier command tree to Bedrock's AvailableCommandsPacket.

use std::cell::{Cell, RefCell};
use std::collections::hash_map::RandomState;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::{Arc, Weak};

use bedrock_protocol_rs::packet::{
    AvailableCommandsPacket, CommandData, CommandEnumConstraint, CommandEnumData, CommandFlag, CommandOverloadData,
    CommandParamData, CommandPermissionLevel,
};

use geyserite_api::event::java::{CommandInfo, ServerDefineCommandsEvent};
use geyserite_api::EventBus;
use geyserite_protocol_java::data::{AttributeType, CommandNode, CommandParser, CommandProperties};
use geyserite_protocol_java::packets::ClientboundCommandsPacket;

use crate::registry::java::Keys;
use crate::session::command_names::CommandNames;
use crate::session::lifecycle::SessionConnection;
use crate::session::GeyserSession;
use crate::translator::PacketTranslator;
use crate::util::entity_utils::EntityUtils;
use crate::Geyser;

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
            session.send_packet(&AvailableCommandsPacket::with_commands(vec![fake_help_command()]));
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
        let ServerCommands { commands, names: mut known_aliases, known, restricted, without_parameters, left_out } =
            ServerCommands::new(&context, root, nodes, |name| {
                registry.map_or_else(String::new, |registry| registry.description(name, &session.locale()))
            });
        if without_parameters + left_out > 0 {
            tracing::warn!(
                "The server has more commands than can be shown: {without_parameters} are shown without their \
                 parameters and {left_out} not at all. Either some of them have too many ways to use them, or \
                 there are simply too many commands"
            );
        }
        let mut commands = commands.list;

        session.set_command_names(known, restricted);

        if let (Some(geyser), Some(connection)) = (Geyser::try_instance(), session.get_arc()) {
            let infos = commands.iter().map(BedrockCommandInfo::info).collect();
            let mut event = ServerDefineCommandsEvent::new(Box::new(SessionConnection::new(connection)), infos);
            geyser.event_bus().fire(&mut event);
            if event.is_cancelled() {
                return;
            }
            keep_commands(&mut commands, event.commands());
        }

        let mut command_data: Vec<CommandData> = commands.into_iter().map(BedrockCommandInfo::build).collect();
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

    /// Help is never merged with other commands, so it doesn't have to be looked for in the names
    fn is_help(&self) -> bool {
        self.names[0] == "help"
    }

    /// Merging help causes Bedrock to fall back to its own help command.
    /// <https://github.com/GeyserMC/Geyser/issues/2573>
    fn can_be_merged_with(&self, other: &Self) -> bool {
        self.is_help() == other.is_help() && self.description == other.description && self.overloads == other.overloads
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

/// The commands of one packet. Finds those that take the same parameters by their hash.
#[derive(Default)]
struct Commands {
    list: Vec<BedrockCommandInfo>,
    by_hash: HashMap<u64, usize>,
    hasher: RandomState,
}

impl Commands {
    /// Adds the names to a command that takes the same parameters, if there is one. Otherwise this
    /// is a new one, and its index is returned.
    fn add(&mut self, command: BedrockCommandInfo) -> Option<usize> {
        let hash = self.hash(&command);
        match self.by_hash.get(&hash).map(|&index| &mut self.list[index]) {
            Some(known) if known.can_be_merged_with(&command) => {
                known.names.extend(command.names);
                None
            }
            _ => {
                let index = self.list.len();
                self.by_hash.insert(hash, index);
                self.list.push(command);
                Some(index)
            }
        }
    }

    /// Equal enums of one packet are the same one, see `CommandBuilderContext::share`
    fn hash(&self, command: &BedrockCommandInfo) -> u64 {
        let mut hasher = self.hasher.build_hasher();
        (command.is_help(), &command.description, command.overloads.len()).hash(&mut hasher);
        for overload in &command.overloads {
            overload.parameters.len().hash(&mut hasher);
            for parameter in &overload.parameters {
                let values = parameter.enum_data.as_ref().map(Arc::as_ptr);
                (&parameter.name, parameter.param_type, parameter.optional, values).hash(&mut hasher);
            }
        }
        hasher.finish()
    }
}

/// The commands of a server, with as many parameters as there is room for
#[derive(Default)]
struct ServerCommands {
    commands: Commands,
    names: HashSet<String>,
    known: CommandNames,
    /// Those that only some players may use
    restricted: CommandNames,
    without_parameters: usize,
    left_out: usize,
}

impl ServerCommands {
    /// Java has no limit here. If there is not enough room, the most expensive commands lose their
    /// parameters first, because then the fewest commands do.
    fn new(
        context: &CommandBuilderContext,
        root: &CommandNode,
        nodes: &[CommandNode],
        description: impl Fn(&str) -> String,
    ) -> Self {
        let mut all = Self::default();
        let mut room = Room { left: MAX_BYTES, costs: BinaryHeap::new() };
        let mut work_left = MAX_WORK;
        let mut seen = HashSet::new();
        for &index in &root.child_indices {
            let Some(node) = node_at(nodes, index).filter(|_| seen.insert(index)) else { continue };
            // Make sure we don't have duplicated commands (happens if there is more than 1 root node)
            let name = node.get_name().to_lowercase();
            if !all.names.insert(name.clone()) {
                continue;
            }
            all.known.add(&name);
            if node.allows_restricted {
                all.restricted.add(&name);
            }

            if !room.take(BYTES_PER_PARAMETER + name.len(), &mut all) {
                all.left_out += 1;
                // Geyser may have one with this name
                all.names.remove(&name);
                continue;
            }

            let limit = room.for_parameters().min(work_left / 16);
            context.bytes_left.set(limit);
            let overloads = overloads(context, node, nodes).unwrap_or_else(|TooComplex| {
                all.without_parameters += 1;
                Vec::new()
            });
            let cost = limit - context.bytes_left.get();
            work_left -= cost;

            let has_parameters = !overloads.is_empty();
            let command = BedrockCommandInfo { description: description(&name), names: vec![name], overloads };
            if let Some(index) = all.commands.add(command).filter(|_| has_parameters) {
                room.take(cost, &mut all);
                room.costs.push((cost, index));
            }
        }
        all
    }
}

/// How much more can be sent
struct Room {
    left: usize,
    /// What the parameters of a command took, and its index
    costs: BinaryHeap<(usize, usize)>,
}

impl Room {
    /// Parameters that take more than this would be the first ones to be removed again
    fn for_parameters(&self) -> usize {
        self.costs.peek().map_or(self.left, |&(largest, _)| largest.max(self.left))
    }

    /// Removes parameters until there is enough room
    fn take(&mut self, bytes: usize, all: &mut ServerCommands) -> bool {
        while self.left < bytes {
            let Some((cost, index)) = self.costs.pop() else { return false };
            let command = &mut all.commands.list[index];
            command.overloads = Vec::new();
            all.without_parameters += command.names.len();
            self.left += cost;
        }
        self.left -= bytes;
        true
    }
}

/// Removes what an extension removed
fn keep_commands(commands: &mut Vec<BedrockCommandInfo>, kept: &[CommandInfo]) {
    let kept: HashSet<_> = kept.iter().map(|command| &command.name).collect();
    commands.retain(|command| kept.contains(&command.names[0]));
}

/// The command flags, set to NOT_CHEAT so known commands can be used while achievements are enabled.
pub(crate) fn not_cheat() -> HashSet<CommandFlag> {
    HashSet::from([CommandFlag::NotCheat])
}

pub(crate) fn aliases(command: &str, names: &[String]) -> CommandEnumData {
    CommandEnumData {
        name: format!("{command}Aliases"),
        values: names.iter().map(|name| (name.clone(), HashSet::from([CommandEnumConstraint::AllowAliases]))).collect(),
        is_soft: false,
    }
}

/// Ported from: `JavaCommandsTranslator.createFakeHelpCommand()`.
fn fake_help_command() -> CommandData {
    BedrockCommandInfo { names: vec!["help".to_string()], description: String::new(), overloads: Vec::new() }.build()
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
/// then, here only that one has no parameters.
const MAX_DEPTH: usize = 200;

/// Arguments can be shared, so a few of them can make billions of ways to use a command, for example
/// 40 times two arguments that both go on with the next two. Java has no limit for this, but there it
/// ends with an `OutOfMemoryError` that only loses the packet, and here with the whole process.
/// Vanilla needs 0.6 MiB of it, and a server with 2,000 more commands of plugins 1.7 MiB.
const MAX_BYTES: usize = 8 << 20;
/// Parameters that are removed again took time, too. A command only gets a part of what is left of it, so that
/// a few endless ones don't take the parameters of all others.
const MAX_WORK: usize = 8 * MAX_BYTES;
/// A command or parameter with its place in the lists
const BYTES_PER_PARAMETER: usize = 128;
/// The enum of a literal
const BYTES_PER_LITERAL: usize = 256;
/// Looking at a node takes no memory, but has to end, too
const BYTES_PER_STEP: usize = 8;

#[derive(Debug, PartialEq, Eq)]
struct TooComplex;

/// The depth of what a parameter contains
fn deeper(depth: usize) -> Result<usize, TooComplex> {
    if depth < MAX_DEPTH {
        Ok(depth + 1)
    } else {
        Err(TooComplex)
    }
}

/// Every way to use a command.
///
/// Ported from: `JavaCommandsTranslator.getParams(GeyserSession, CommandNode, CommandNode[])`.
fn overloads(
    context: &CommandBuilderContext,
    node: &CommandNode,
    nodes: &[CommandNode],
) -> Result<Vec<CommandOverloadData>, TooComplex> {
    // Check if the command is an alias and redirect it
    let node = node.redirect_index.and_then(|index| node_at(nodes, index)).unwrap_or(node);
    let mut overloads = Vec::new();
    for parameter in ParamInfo::children_of(context, node, None, nodes, 0)? {
        let ways = parameter.tree(context)?;
        overloads.extend(ways.into_iter().map(|parameters| CommandOverloadData { chaining: false, parameters }));
    }
    Ok(overloads)
}

/// What Bedrock shows for a Java argument.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ParamKind {
    Type(i32),
    Enum(Arc<CommandEnumData>),
}

/// What building the commands of one packet has found out and used up.
///
/// Ported from: `JavaCommandsTranslator.CommandBuilderContext`.
struct CommandBuilderContext<'a> {
    session: Option<&'a GeyserSession>,
    /// What an argument type is shown as, with the registry of those that name one
    kinds: RefCell<HashMap<(CommandParser, String), ParamKind>>,
    /// Literals with the same values, by their hash
    /// Those of commands that lost their parameters are not needed anymore
    literals: RefCell<HashMap<u64, Weak<CommandEnumData>>>,
    hasher: RandomState,
    bytes_left: Cell<usize>,
}

impl<'a> CommandBuilderContext<'a> {
    fn new(session: impl Into<Option<&'a GeyserSession>>) -> Self {
        Self {
            session: session.into(),
            kinds: RefCell::default(),
            literals: RefCell::default(),
            hasher: RandomState::new(),
            bytes_left: Cell::new(MAX_BYTES),
        }
    }

    /// Fails when the packet has used up what it may
    fn spend(&self, bytes: usize) -> Result<(), TooComplex> {
        let left = self.bytes_left.get().checked_sub(bytes).ok_or(TooComplex)?;
        self.bytes_left.set(left);
        Ok(())
    }

    /// The nodes that may follow. A server can list as many as it wants, also some that don't exist.
    fn children<'c, 'n>(
        &'c self,
        node: &'c CommandNode,
        nodes: &'n [CommandNode],
    ) -> impl Iterator<Item = Result<&'n CommandNode, TooComplex>> + use<'a, 'c, 'n> {
        node.child_indices.iter().filter_map(move |&index| match self.spend(BYTES_PER_STEP) {
            Ok(()) => node_at(nodes, index).map(Ok),
            Err(error) => Some(Err(error)),
        })
    }

    /// Makes one of equal enums, so that comparing them later is only looking at the address
    fn share(&self, values: &mut Arc<CommandEnumData>) {
        let hash = values.content_hash(&self.hasher);
        let mut literals = self.literals.borrow_mut();
        match literals.get(&hash).and_then(Weak::upgrade) {
            Some(known) if known == *values => *values = known,
            Some(_) => {}
            None => {
                literals.insert(hash, Arc::downgrade(values));
            }
        }
    }

    /// All parameters of a type share their values
    fn kind(&self, parser: CommandParser, properties: &CommandProperties) -> Result<ParamKind, TooComplex> {
        let registry = match properties {
            CommandProperties::Resource { registry_key } => registry_key.as_str(),
            _ => "",
        };
        self.spend(registry.len())?;
        let key = (parser, registry.to_string());
        let mut kinds = self.kinds.borrow_mut();
        Ok(kinds.entry(key).or_insert_with(|| self.load_kind(parser, registry)).clone())
    }

    /// The names of everything in a registry
    fn names(&self, registry: &str) -> Vec<String> {
        let Some(session) = self.session else { return Vec::new() };
        let registries = session.java_registries();
        registries.keys(registry).into_iter().flat_map(Keys::keys).map(str::to_string).collect()
    }

    /// Ported from: `JavaCommandsTranslator.mapCommandType(CommandBuilderContext, CommandNode)`.
    fn load_kind(&self, parser: CommandParser, registry: &str) -> ParamKind {
        let hard_enum = |name: &str, values| ParamKind::Enum(Arc::new(CommandEnumData::hard_enum(name, values)));
        let strings = |name, values: &[&str]| hard_enum(name, values.iter().map(ToString::to_string).collect());
        let of_session = |load: fn(&GeyserSession) -> Vec<String>| self.session.map(load).unwrap_or_default();
        match parser {
            CommandParser::Float | CommandParser::Rotation | CommandParser::Double => ParamKind::Type(param::FLOAT),
            CommandParser::Integer | CommandParser::Long => ParamKind::Type(param::INT),
            CommandParser::Entity | CommandParser::GameProfile => ParamKind::Type(param::TARGET),
            CommandParser::BlockPos => ParamKind::Type(param::BLOCK_POSITION),
            CommandParser::ColumnPos | CommandParser::Vec3 => ParamKind::Type(param::POSITION),
            CommandParser::Message => ParamKind::Type(param::MESSAGE),
            CommandParser::NbtCompoundTag | CommandParser::NbtTag | CommandParser::NbtPath => {
                ParamKind::Type(param::JSON)
            }
            CommandParser::ResourceLocation | CommandParser::Function => ParamKind::Type(param::FILE_PATH),
            CommandParser::Bool => strings("bool", &["true", "false"]),
            CommandParser::Operation => ParamKind::Type(param::OPERATOR),
            CommandParser::BlockState => hard_enum("block_state", self.names("minecraft:block")),
            CommandParser::ItemStack => hard_enum("item_stack", self.names("minecraft:item")),
            CommandParser::TeamColor => strings("team_color", &VALID_COLORS),
            CommandParser::ScoreboardSlot => {
                let teams = VALID_COLORS.iter().map(|color| format!("sidebar.team.{color}"));
                let slots = ["list", "sidebar", "belowName"].iter().map(ToString::to_string);
                hard_enum("scoreboard_slot", slots.chain(teams).collect())
            }
            // The names mitigate <https://github.com/GeyserMC/Geyser/issues/3411>, but not perfectly
            CommandParser::Resource | CommandParser::ResourceOrTag => match registry {
                "minecraft:attribute" => hard_enum(
                    "attribute",
                    (0..)
                        .map_while(AttributeType::from_id)
                        .map(|attribute| attribute.identifier().to_string())
                        .collect(),
                ),
                "minecraft:enchantment" => hard_enum("enchantment", self.names(registry)),
                "minecraft:entity_type" => {
                    // Java takes them from its definitions, which these two don't have
                    let mut names = self.names(registry);
                    names.retain(|name| !matches!(&**name, "minecraft:block_display" | "minecraft:item_display"));
                    hard_enum("entity_type", names)
                }
                "minecraft:mob_effect" => hard_enum("mob_effect", EntityUtils::get_all_effect_identifiers()),
                // Biomes stay a string: `WorldManager.getBiomeIdentifiers` knows none in standalone
                _ => ParamKind::Type(param::STRING),
            },
            CommandParser::Dimension => hard_enum("dimension", of_session(GeyserSession::levels)),
            // Note: as of Java 1.19.3, objectives are currently parsed from the server
            CommandParser::Team => ParamKind::Enum(Arc::new(CommandEnumData::soft_enum(
                "Geyser_Teams",
                of_session(|session| session.scoreboard().team_names()),
            ))),
            _ => ParamKind::Type(param::STRING),
        }
    }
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
    ) -> Result<Vec<Self>, TooComplex> {
        let mut children: Vec<Self> = Vec::new();
        // `executable` means a node "constitutes a valid command."
        // Therefore, any children of the parameter must simply be optional.
        let optional = parent.executable;

        for node in context.children(parent, nodes) {
            let node = node?;
            if std::ptr::eq(node, parent) {
                // An argument may have itself as a child
                continue;
            }
            context.spend(BYTES_PER_PARAMETER + node.get_name().len())?;
            let name = node.get_name().to_string();

            let Some(parser) = node.parser else {
                // The name is also the name of the enum and its value
                context.spend(BYTES_PER_LITERAL + 2 * name.len())?;
                // Literals that go on the same way are values of one enum, others get an overload
                // of their own
                let mut known = None;
                for child in &mut children {
                    if is_compatible(context, nodes, child.node, node, depth)? {
                        known = Some(child);
                        break;
                    }
                }
                if let Some(known) = known {
                    known.data.optional = optional;
                    if let Some(values) = &mut known.data.enum_data {
                        Arc::make_mut(values).values.insert(name, HashSet::new());
                    }
                } else {
                    children.push(Self {
                        node,
                        data: CommandParamData {
                            enum_data: Some(Arc::new(CommandEnumData::hard_enum(name.clone(), vec![name.clone()]))),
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
            match context.kind(parser, &node.properties)? {
                ParamKind::Enum(values) => data.enum_data = Some(values),
                ParamKind::Type(param_type) => {
                    data.param_type = param_type;
                    // Bedrock throws a fit if an optional message comes after a string or target
                    // Example vanilla commands: ban-ip, ban, and kick
                    if param_type == param::MESSAGE
                        && parent_data.is_some_and(|parent| {
                            parent.enum_data.is_none() && matches!(parent.param_type, param::STRING | param::TARGET)
                        })
                    {
                        data.optional = false;
                    }
                }
            }
            children.push(Self { node, data, children: Vec::new() });
        }

        for child in &mut children {
            if let (None, Some(values)) = (child.node.parser, &mut child.data.enum_data) {
                context.share(values);
            }
            child.children = Self::children_of(context, child.node, Some(&child.data), nodes, deeper(depth)?)?;
        }
        Ok(children)
    }

    /// The parameters of every way through this node.
    ///
    /// Ported from: `ParamInfo.getTree()`.
    fn tree(&self, context: &CommandBuilderContext) -> Result<Vec<Vec<CommandParamData>>, TooComplex> {
        let mut rests = Vec::new();
        for child in &self.children {
            rests.extend(child.tree(context)?);
        }
        if rests.is_empty() {
            rests.push(Vec::new());
        }
        let mut ways = Vec::with_capacity(rests.len());
        for rest in rests {
            context.spend(BYTES_PER_PARAMETER + self.data.name.len())?;
            ways.push(std::iter::once(self.data.clone()).chain(rest).collect());
        }
        Ok(ways)
    }
}

/// Whether two nodes can be shown as one overload.
///
/// `gamerule doDaylightCycle true` and `gamerule announceAdvancements false` can, because both
/// take a boolean. `gamerule randomTickSpeed 3` takes a number and gets an overload of its own.
///
/// Ported from: `ParamInfo.isCompatible(CommandNode[], CommandNode, CommandNode)`.
fn is_compatible(
    context: &CommandBuilderContext,
    nodes: &[CommandNode],
    a: &CommandNode,
    b: &CommandNode,
    depth: usize,
) -> Result<bool, TooComplex> {
    context.spend(BYTES_PER_STEP)?;
    if std::ptr::eq(a, b) {
        return Ok(true);
    }
    if a.parser != b.parser || a.child_indices.len() != b.child_indices.len() {
        return Ok(false);
    }
    let depth = deeper(depth)?;
    for a in context.children(a, nodes) {
        let a = a?;
        let mut has_compatible = false;
        for b in context.children(b, nodes) {
            if is_compatible(context, nodes, a, b?, depth)? {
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
    use crate::test_allocator::peak;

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
        let command = |name: &str| {
            BedrockCommandInfo { names: vec![name.to_string()], description: String::new(), overloads: Vec::new() }
                .build()
        };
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
            (CommandParser::Resource, resource("minecraft:entity_type"), ["marker", "poplar_boat"]),
        ] {
            let Ok(ParamKind::Enum(found)) = context.kind(parser, &properties) else {
                panic!("{parser:?} has no names")
            };
            let values = &found.values;
            assert!(values.len() > 150, "{}", values.len());
            for name in names {
                assert!(values.contains_key(&format!("minecraft:{name}")), "{name}");
            }
            assert!(!values.contains_key("minecraft:block_display"), "Geyser can't show it");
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
        let mut commands = Commands::default();
        commands.add(command("msg", Vec::new()));
        commands.add(command("help", Vec::new()));
        commands.add(command("tell", Vec::new()));
        commands.add(command("me", vec![CommandOverloadData::default()]));
        let mut commands = commands.list;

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
            Some(TooComplex)
        );
        // Both have to be compared forever to know whether they are the same
        assert_eq!(
            check(&[
                literal("a", &[1, 2]),
                literal("b", &[3]),
                literal("c", &[4]),
                literal("d", &[1]),
                literal("e", &[2])
            ]),
            Some(TooComplex)
        );
        let mut long: Vec<_> = (1..100_000).map(|next| literal("a", &[next])).collect();
        long.push(literal("a", &[]));
        assert_eq!(check(&long), Some(TooComplex));
    }

    #[test]
    fn a_small_tree_with_billions_of_ways_is_given_up() {
        let check = |nodes: &[CommandNode]| overloads(&CommandBuilderContext::new(None), &nodes[0], nodes).err();
        // Two arguments of different types on every level, both go on with the two of the next one
        let levels = |count: i32| {
            let mut nodes = vec![literal("a", &[1, 2])];
            for next in (1..=count).map(|level| level * 2 + 1) {
                let children: &[i32] = if next < count * 2 { &[next, next + 1] } else { &[] };
                nodes.push(argument("b", CommandParser::Integer, children));
                nodes.push(argument("c", CommandParser::Entity, children));
            }
            nodes
        };
        assert_eq!(overloads_of(&levels(10)).len(), 1024);
        assert_eq!(check(&levels(40)), Some(TooComplex));

        // Two literals that only differ at the end, after 40 levels with two ways each
        let mut nodes = Vec::new();
        for next in (1..=40).map(|level| level * 4) {
            for children in [[next, next + 1], [next + 2, next + 3]] {
                nodes.extend([literal("b", &children), literal("b", &children)]);
            }
        }
        for parser in [CommandParser::Integer, CommandParser::Entity] {
            nodes.extend([argument("c", parser, &[]), argument("c", parser, &[])]);
        }
        let context = CommandBuilderContext::new(None);
        assert_eq!(is_compatible(&context, &nodes, &nodes[0], &nodes[2], 0), Err(TooComplex));
    }

    #[test]
    fn every_index_has_its_price() {
        const MANY: usize = 100_000;
        let check = |nodes: &[CommandNode]| overloads(&CommandBuilderContext::new(None), &nodes[0], nodes).err();
        // 100,000 times a node that is compared with one that has 100,000 children, all of them missing
        let missing = [-1; MANY];
        assert_eq!(
            check(&[literal("a", &[&[1][..], &[2; MANY]].concat()), literal("b", &missing), literal("c", &missing)]),
            Some(TooComplex)
        );
        // The same with nodes that are their own children
        assert_eq!(check(&[literal("a", &[1]), literal("b", &[1; 40 * MANY])]), Some(TooComplex));

        // On every level, both nodes have 100,000 children to look at
        let ring = [[2], [3], [0], [1]].map(|next| literal("a", &next.repeat(MANY)));
        let context = CommandBuilderContext::new(None);
        let used = peak(|| assert_eq!(is_compatible(&context, &ring, &ring[0], &ring[1], 0), Err(TooComplex)));
        assert!(used < 10_000, "{used}");
    }

    #[test]
    fn a_long_registry_key_has_its_price() {
        let arguments = |registry_key: String| {
            let mut argument = argument("a", CommandParser::Resource, &[]);
            argument.properties = CommandProperties::Resource { registry_key };
            let nodes = [literal("give", &[1; 1000]), argument];
            overloads(&CommandBuilderContext::new(None), &nodes[0], &nodes).map(|overloads| overloads.len())
        };
        assert_eq!(arguments("minecraft:item".to_string()), Ok(1000));
        // Is copied and hashed for each of them
        assert_eq!(arguments("a".repeat(32_767)), Err(TooComplex));
    }

    #[tokio::test]
    async fn many_commands_take_little_time() {
        let session = GeyserSession::for_test().await;
        let sent = |count: usize| {
            let names = (0..count).map(|index| literal(&format!("{index:x}"), &[]));
            let root = CommandNode { child_indices: (1..=count as i32).collect(), ..CommandNode::default() };
            let nodes = [root].into_iter().chain(names).collect();
            let start = std::time::Instant::now();
            JavaCommandsTranslator.translate(&session, ClientboundCommandsPacket { nodes, first_node_index: 0 });
            assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
            session.take_sent::<AvailableCommandsPacket>().pop()
        };
        let commands = sent(50_000).unwrap().commands;
        let names = commands.iter().filter_map(|command| command.aliases.as_ref()).map(|aliases| aliases.values.len());
        assert!(names.max().unwrap() > 49_000);
        // Each of them takes memory, so not all are there, but Geyser's own ones come afterwards
        let commands = sent(100_000).unwrap().commands;
        let names: usize =
            commands.iter().filter_map(|command| command.aliases.as_ref()).map(|aliases| aliases.values.len()).sum();
        assert!((60_000..70_000).contains(&names), "{names}");
    }

    #[test]
    fn the_most_expensive_commands_lose_their_parameters_first() {
        // The more arguments a command has, the more it costs
        const COMMANDS: usize = 1_500;
        let arguments = |command: usize| 1 + command * 7 % 100;
        let mut nodes = vec![CommandNode::default()];
        for command in 0..COMMANDS {
            let first = nodes.len() as i32 + 1;
            nodes[0].child_indices.push(first - 1);
            nodes.push(literal(
                &format!("c{command:04}"),
                &(first..first + arguments(command) as i32).collect::<Vec<_>>(),
            ));
            // The names make sure that no two commands are the same
            nodes.extend(
                (0..arguments(command))
                    .map(|index| argument(&format!("{command:04}-{index:02}"), CommandParser::Integer, &[])),
            );
        }
        // One that contains itself, and some with more ways to use them than anybody can count
        let endless = nodes.len() as i32;
        nodes[0].child_indices.push(endless);
        nodes.push(literal("endless", &[endless + 1]));
        nodes.push(literal("a", &[endless + 2]));
        nodes.push(literal("b", &[endless + 1]));
        for name in ["ways1", "ways2", "ways3", "ways4", "ways5"] {
            let ways = nodes.len() as i32;
            nodes[0].child_indices.push(ways);
            nodes.push(literal(name, &[ways + 1, ways + 2]));
            for level in 0..40 {
                let next = ways + 1 + 2 * (level + 1);
                let next: &[i32] = if level < 39 { &[next, next + 1] } else { &[] };
                nodes.extend(["a", "b"].map(|name| argument(name, CommandParser::Integer, next)));
            }
        }

        let check = |nodes: &[CommandNode]| {
            let all = ServerCommands::new(&CommandBuilderContext::new(None), &nodes[0], nodes, |_| String::new());
            assert_eq!((all.names.len(), all.left_out), (COMMANDS + 6, 0));
            let mut shown = [0; 101];
            let mut without = Vec::new();
            for command in &all.commands.list {
                match command.overloads.len() {
                    0 => without.extend(&command.names),
                    count => shown[count] += command.names.len(),
                }
            }
            assert_eq!(all.without_parameters, without.len());
            let bad = without.iter().filter(|name| **name == "endless" || name.starts_with("ways"));
            assert_eq!(bad.count(), 6);
            // Up to some size all are there, and above it none
            let largest = shown.iter().rposition(|&count| count > 0).unwrap();
            assert!((50..90).contains(&largest), "{largest}");
            assert!(shown[1..largest].iter().all(|&count| count == COMMANDS / 100), "{shown:?}");
        };
        check(&nodes);
        nodes[0].child_indices.reverse();
        check(&nodes);
    }

    #[test]
    fn commands_with_equal_literals_share_them() {
        let nodes = [
            literal("time", &[2, 3]),
            literal("plugin:time", &[4, 5]),
            literal("day", &[]),
            literal("night", &[]),
            literal("day", &[]),
            literal("night", &[]),
            literal("a", &[4]),
        ];
        let context = CommandBuilderContext::new(None);
        let mut commands = Commands::default();
        for node in [&nodes[0], &nodes[1], &nodes[6]] {
            let (names, overloads) = (vec![node.get_name().to_string()], overloads(&context, node, &nodes).unwrap());
            commands.add(BedrockCommandInfo { names, description: String::new(), overloads });
        }
        assert_eq!(
            commands.list.iter().map(|command| command.names.join(" ")).collect::<Vec<_>>(),
            ["time plugin:time", "a"]
        );
        assert_eq!(values(&commands.list[0].overloads[0].parameters[0]), ["day", "night"]);
        assert_eq!(values(&commands.list[1].overloads[0].parameters[0]), ["day"]);

        // Commands that lose their parameters don't keep them in memory
        let in_memory = || context.literals.borrow().values().filter(|it| it.strong_count() > 0).count();
        assert_eq!(in_memory(), 2);
        drop(commands);
        assert_eq!(in_memory(), 0);
    }

    #[test]
    fn parameters_of_one_type_share_their_values() {
        let nodes = [
            literal("give", &[1, 2]),
            argument("item", CommandParser::ItemStack, &[]),
            argument("other", CommandParser::ItemStack, &[]),
        ];
        let overloads = overloads_of(&nodes);
        let [a, b] = [0, 1].map(|way: usize| overloads[way].parameters[0].enum_data.as_ref().unwrap());
        assert_eq!(a.name, "item_stack");
        assert!(Arc::ptr_eq(a, b));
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
