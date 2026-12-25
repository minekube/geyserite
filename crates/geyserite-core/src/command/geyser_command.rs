//! Ported from: org/geysermc/geyser/command/GeyserCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/GeyserCommand.java

use std::sync::Arc;

use geyserite_api::TriState;

use super::{CommandRegistry, GeyserCommandSource};

/// The root of the commands that come with Geyser.
pub const DEFAULT_ROOT_COMMAND: &str = "geyser";

/// A command below `/geyser`, or below the root command of an extension.
pub struct GeyserCommand {
    pub root: String,
    pub name: String,
    /// A key of the Geyser translations, or the description itself
    pub description: String,
    /// Everyone may use a command with a blank permission.
    pub permission: String,
    /// Who has the permission if nothing else says so. `None` leaves that to others.
    pub permission_default: Option<TriState>,
    /// Not for the console
    pub player_only: bool,
    /// Only for players on this Geyser
    pub bedrock_only: bool,
    pub aliases: Vec<String>,
    pub arguments: Arguments,
    /// The id of the extension the command belongs to
    pub extension: Option<String>,
    execute: Box<dyn Fn(&CommandContext) + Send + Sync>,
}

/// What may follow the name of a command.
#[derive(Debug, Clone, Copy)]
pub enum Arguments {
    None,
    One(Argument),
    /// More commands. One of them may be left out only if the command itself does something.
    Subcommands(&'static [(&'static str, Option<Argument>)]),
}

#[derive(Debug, Clone, Copy)]
pub struct Argument {
    pub name: &'static str,
    pub required: bool,
    pub kind: ArgumentKind,
}

#[derive(Debug, Clone, Copy)]
pub enum ArgumentKind {
    Word,
    /// Everything up to the end
    Text,
    /// Any number of words, usually some of these
    Words(&'static [&'static str]),
}

/// One use of a command.
pub struct CommandContext<'a> {
    pub registry: &'a CommandRegistry,
    pub source: &'a Arc<dyn GeyserCommandSource>,
    pub command: &'a GeyserCommand,
    /// Which one was used, if there are any
    pub subcommand: Option<&'static str>,
    /// What was typed for the argument, without spaces around it
    pub argument: &'a str,
}

impl GeyserCommand {
    /// A command that everyone may use as `permission_default` says.
    pub fn new(
        name: &str,
        description: &str,
        permission: &str,
        permission_default: Option<TriState>,
        execute: impl Fn(&CommandContext) + Send + Sync + 'static,
    ) -> Self {
        Self {
            root: DEFAULT_ROOT_COMMAND.to_owned(),
            name: name.to_owned(),
            description: description.to_owned(),
            permission: permission.to_owned(),
            permission_default,
            player_only: false,
            bedrock_only: false,
            aliases: Vec::new(),
            arguments: Arguments::None,
            extension: None,
            execute: Box::new(execute),
        }
    }

    /// Only for players on this Geyser.
    pub fn bedrock_only(mut self) -> Self {
        self.player_only = true;
        self.bedrock_only = true;
        self
    }

    pub fn alias(mut self, alias: &str) -> Self {
        self.aliases.push(alias.to_owned());
        self
    }

    pub fn arguments(mut self, arguments: Arguments) -> Self {
        self.arguments = arguments;
        self
    }

    pub(super) fn execute(&self, context: &CommandContext) {
        (self.execute)(context);
    }

    pub(super) fn is_called(&self, name: &str) -> bool {
        self.names().any(|known| known.eq_ignore_ascii_case(name))
    }

    /// The name and the aliases.
    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.name.as_str()).chain(self.aliases.iter().map(String::as_str))
    }
}
