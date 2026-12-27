//! Finds and runs commands, for the console and for players.
//!
//! Ported from: org/geysermc/geyser/command/CommandRegistry.java
//! Ported from: org/geysermc/geyser/command/ExceptionHandlers.java
//! Ported from: org/geysermc/geyser/command/GeyserPermission.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/CommandRegistry.java

use std::collections::{BTreeMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::sync::Arc;

use bedrock_protocol_rs::packet::{CommandData, CommandEnumData, CommandOverloadData, CommandParamData};
use geyserite_api::{
    CommandSource, EventBus, GeyserRegisterPermissionCheckersEvent, GeyserRegisterPermissionsEvent, TriState,
};

use super::permission::PermissionManager;
use super::DEFAULT_ROOT_COMMAND;
use super::{defaults, Argument, ArgumentKind, Arguments, CommandContext, GeyserCommand, GeyserCommandSource};
use crate::event::{GeyserDefineCommandsEvent, GeyserEventBus};
use crate::extension::Extension;
use crate::permissions::Permissions;
use crate::text::{GeyserLocale, MinecraftLocale, RED};
use crate::translator::protocol::java::commands::{aliases, not_cheat, param};

const ROOT_PERMISSION: &str = "geyser.command";

pub struct CommandRegistry {
    /// `/geyser`, then one for each extension with commands
    roots: Vec<Root>,
    permissions: PermissionManager,
}

struct Root {
    name: String,
    permission: String,
    /// The name of the extension it belongs to
    extension: Option<String>,
    commands: Vec<Arc<GeyserCommand>>,
}

/// Why a command didn't run.
enum Refusal<'a> {
    NoSuchCommand,
    /// Without a command, it is about the root.
    NoPermission(Option<&'a GeyserCommand>),
    /// What would have been right
    InvalidSyntax(String),
}

impl CommandRegistry {
    /// Registers all commands, also those of the program and the extensions.
    pub fn new(
        own: Vec<GeyserCommand>,
        extensions: &[Arc<dyn Extension>],
        events: &GeyserEventBus,
        config_folder: &Path,
    ) -> Self {
        let mut checkers = GeyserRegisterPermissionCheckersEvent::default();
        events.fire(&mut checkers);
        let permissions = PermissionManager::load(config_folder, checkers.into_checkers());

        let mut geyser = Root {
            name: DEFAULT_ROOT_COMMAND.to_owned(),
            permission: ROOT_PERMISSION.to_owned(),
            extension: None,
            commands: Vec::new(),
        };
        for command in defaults::all(extensions).into_iter().chain(own) {
            geyser.register(command);
        }
        let mut define = GeyserDefineCommandsEvent::new(geyser.commands.clone());
        events.fire(&mut define);

        let mut roots = vec![geyser];
        for command in define.into_registered() {
            let Some(extension) =
                extensions.iter().find(|extension| Some(extension.description().id()) == command.extension.as_deref())
            else {
                tracing::error!("Command {} belongs to an extension that isn't there", command.name);
                continue;
            };
            let description = extension.description();
            let index = roots.iter().position(|root| root.name == command.root).unwrap_or_else(|| {
                let mut root = Root {
                    name: command.root.clone(),
                    permission: format!("geyser.extension.{}.command", description.id()),
                    extension: Some(description.name().to_owned()),
                    commands: Vec::new(),
                };
                let mut help = defaults::help(
                    "geyser.commands.exthelp.desc",
                    &format!("geyser.command.exthelp.{}", description.id()),
                );
                help.root = command.root.clone();
                root.register(help);
                roots.push(root);
                roots.len() - 1
            });
            assert!(
                roots[index].extension.as_deref() == Some(description.name()),
                "The root command {} of extension {} is already taken",
                command.root,
                description.name()
            );
            roots[index].register(command);
        }
        Self { roots, permissions }
    }

    /// Asks everyone who has which permission by default.
    pub fn register_permissions(&self, events: &GeyserEventBus) {
        let mut event = GeyserRegisterPermissionsEvent::default();
        let mut defaults = BTreeMap::new();
        for root in &self.roots {
            defaults.insert(root.permission.as_str(), TriState::True);
            for command in &root.commands {
                if let (Some(default), false) = (command.permission_default, command.permission.trim().is_empty()) {
                    defaults.insert(&command.permission, default);
                }
            }
        }
        for (permission, default) in defaults {
            event.register(permission, default);
        }
        for (permission, default) in Permissions::all_permissions() {
            event.register(permission, *default);
        }
        events.fire(&mut event);
        for (permission, default) in event.permissions() {
            self.permissions.register(permission, *default);
        }
    }

    pub fn has_permission(&self, source: &dyn CommandSource, permission: &str) -> bool {
        self.permissions.has_permission(source, permission)
    }

    /// Whether Geyser has commands that start with this.
    pub fn has_root(&self, name: &str) -> bool {
        self.roots.iter().any(|root| root.name == name)
    }

    /// The commands of a root.
    pub fn commands(&self, root: &str) -> &[Arc<GeyserCommand>] {
        self.roots.iter().find(|known| known.name == root).map_or(&[], |root| &root.commands)
    }

    /// The description of a root command, or nothing if it isn't one of Geyser.
    pub fn description(&self, command: &str, locale: &str) -> String {
        match self.roots.iter().find(|root| root.name == command) {
            Some(Root { extension: Some(extension), .. }) => {
                GeyserLocale::get_player_locale_string("geyser.command.root.extension", locale, &[extension])
            }
            Some(_) => GeyserLocale::get_player_locale_string("geyser.command.root.geyser", locale, &[]),
            None => String::new(),
        }
    }

    /// Runs what somebody typed, without a slash. What a player may not use goes to the Java server, which
    /// might have a command with that name.
    pub fn run_command(&self, source: &Arc<dyn GeyserCommandSource>, input: &str) {
        let refusal = match self.find(source, input) {
            Ok(context) => {
                if catch_unwind(AssertUnwindSafe(|| context.command.execute(&context))).is_err() {
                    // The panic itself is in the log already
                    source.send_message(&MinecraftLocale::get_locale_string("command.failed", &source.locale()));
                }
                return;
            }
            Err(refusal) => refusal,
        };
        if let (Refusal::NoSuchCommand | Refusal::NoPermission(_), Some(session)) = (&refusal, source.session()) {
            session.send_command_packet(input);
            return;
        }
        match refusal {
            Refusal::NoSuchCommand => source.send_locale_string("geyser.command.not_found", &[]),
            Refusal::NoPermission(Some(command)) if command.bedrock_only && source.connection().is_none() => {
                self.send_error(source, "geyser.command.bedrock_only");
            }
            Refusal::NoPermission(Some(command)) if command.player_only && source.player_uuid().is_none() => {
                self.send_error(source, "geyser.command.player_only");
            }
            Refusal::NoPermission(_) => source.send_locale_string("geyser.command.permission_fail", &[]),
            Refusal::InvalidSyntax(syntax) => source.send_locale_string("geyser.command.invalid_syntax", &[&syntax]),
        }
    }

    fn send_error(&self, source: &Arc<dyn GeyserCommandSource>, key: &str) {
        source.send_message(&(RED.to_owned() + &GeyserLocale::get_player_locale_string(key, &source.locale(), &[])));
    }

    /// What could follow or complete the last word.
    pub fn suggestions(&self, source: &dyn GeyserCommandSource, input: &str) -> Vec<String> {
        let start = input.rfind(char::is_whitespace).map_or(0, |space| space + 1);
        let (before, last) = input.split_at(start);
        let before: Vec<&str> = before.split_whitespace().collect();

        let mut possible: Vec<&str> = match before.split_first() {
            None => self
                .roots
                .iter()
                .filter(|root| self.may_use_root(source, root))
                .map(|root| root.name.as_str())
                .collect(),
            Some((root, rest)) => {
                let Some(root) = self.roots.iter().find(|known| known.name.eq_ignore_ascii_case(root)) else {
                    return Vec::new();
                };
                let usable = root.commands.iter().filter(|command| self.may_use(source, command));
                match rest.split_first() {
                    None => usable.map(|command| command.name.as_str()).collect(),
                    Some((name, typed)) => match usable.into_iter().find(|command| command.is_called(name)) {
                        Some(command) => argument_suggestions(command.arguments, typed),
                        None => Vec::new(),
                    },
                }
            }
        };
        let last = last.to_lowercase();
        possible.retain(|name| name.to_lowercase().contains(&last));
        possible.sort_unstable();
        possible.into_iter().map(str::to_owned).collect()
    }

    /// Adds the commands of Geyser to the ones of the Java server, for the client to show.
    pub fn export(
        &self,
        source: &dyn GeyserCommandSource,
        commands: &mut Vec<CommandData>,
        known: &mut HashSet<String>,
    ) {
        for root in &self.roots {
            // If the server already defined the command, let's not crash.
            if !self.has_permission(source, &root.permission) || !known.insert(root.name.clone()) {
                continue;
            }
            let mut usable: Vec<_> =
                root.commands.iter().filter(|command| self.has_permission(source, &command.permission)).collect();
            // Cloud keeps them in this order
            usable.sort_unstable_by(|a, b| a.name.cmp(&b.name));
            commands.push(CommandData {
                name: root.name.clone(),
                // Cloud doesn't know the description
                description: String::new(),
                flags: not_cheat(),
                aliases: Some(aliases(&root.name, std::slice::from_ref(&root.name))),
                overloads: usable.into_iter().flat_map(|command| overloads(command)).collect(),
                ..Default::default()
            });
        }
    }

    fn may_use(&self, source: &dyn GeyserCommandSource, command: &GeyserCommand) -> bool {
        (!command.bedrock_only || source.connection().is_some())
            && (!command.player_only || source.player_uuid().is_some())
            && self.has_permission(source, &command.permission)
    }

    /// Something below a root is enough to use it.
    fn may_use_root(&self, source: &dyn GeyserCommandSource, root: &Root) -> bool {
        self.has_permission(source, &root.permission)
            || root.commands.iter().any(|command| self.may_use(source, command))
    }

    fn find<'a>(
        &'a self,
        source: &'a Arc<dyn GeyserCommandSource>,
        input: &'a str,
    ) -> Result<CommandContext<'a>, Refusal<'a>> {
        let (name, rest) = next_word(input);
        let root = self.roots.iter().find(|root| root.name.eq_ignore_ascii_case(name)).ok_or(Refusal::NoSuchCommand)?;
        if !self.may_use_root(&**source, root) {
            return Err(Refusal::NoPermission(None));
        }
        let (name, rest) = next_word(rest);
        if name.is_empty() {
            // Only the root shows the help
            let help = &root.commands[0];
            return if self.has_permission(&**source, &root.permission) && self.may_use(&**source, help) {
                Ok(self.context(source, help, None, ""))
            } else {
                Err(Refusal::NoPermission(None))
            };
        }
        let Some(command) = root.commands.iter().find(|command| command.is_called(name)) else {
            let mut names: Vec<&str> = root
                .commands
                .iter()
                .filter(|command| self.may_use(&**source, command))
                .map(|command| command.name.as_str())
                .collect();
            names.sort_unstable();
            return Err(Refusal::InvalidSyntax(format!("{} {}", root.name, names.join("|"))));
        };
        if !self.may_use(&**source, command) {
            return Err(Refusal::NoPermission(Some(command)));
        }

        let syntax = format!("{} {}", root.name, command.name);
        let (subcommand, argument) = match command.arguments {
            Arguments::None => (None, None),
            Arguments::One(argument) => (None, Some(argument)),
            Arguments::Subcommands(_) if rest.is_empty() => (None, None),
            Arguments::Subcommands(subcommands) => {
                let (name, rest) = next_word(rest);
                let Some((name, argument)) = subcommands.iter().find(|(known, _)| known.eq_ignore_ascii_case(name))
                else {
                    let mut names: Vec<&str> = subcommands.iter().map(|(name, _)| *name).collect();
                    names.sort_unstable();
                    return Err(Refusal::InvalidSyntax(format!("{syntax} {}", names.join("|"))));
                };
                let typed = check_argument(*argument, rest, format!("{syntax} {name}"))?;
                return Ok(self.context(source, command, Some(name), typed));
            }
        };
        Ok(self.context(source, command, subcommand, check_argument(argument, rest, syntax)?))
    }

    fn context<'a>(
        &'a self,
        source: &'a Arc<dyn GeyserCommandSource>,
        command: &'a GeyserCommand,
        subcommand: Option<&'static str>,
        argument: &'a str,
    ) -> CommandContext<'a> {
        CommandContext { registry: self, source, command, subcommand, argument }
    }
}

impl Root {
    /// # Panics
    /// If there already is such a command.
    fn register(&mut self, command: GeyserCommand) {
        assert!(
            !self.commands.iter().any(|known| known.is_called(&command.name)),
            "Command with root={}, name={} already registered",
            self.name,
            command.name
        );
        tracing::debug!(
            "{}",
            GeyserLocale::get_locale_string_log_args(
                "geyser.commands.registered",
                &[&format!("{} {}", self.name, command.name)]
            )
        );
        self.commands.push(Arc::new(command));
    }
}

/// The first word, and what follows it without the spaces around it.
fn next_word(input: &str) -> (&str, &str) {
    let input = input.trim();
    let (word, rest) = input.split_once(char::is_whitespace).unwrap_or((input, ""));
    (word, rest.trim_start())
}

fn check_argument(argument: Option<Argument>, typed: &str, syntax: String) -> Result<&str, Refusal<'static>> {
    match argument {
        Some(argument) if typed.is_empty() && argument.required => {
            Err(Refusal::InvalidSyntax(format!("{syntax} <{}>", argument.name)))
        }
        None if !typed.is_empty() => Err(Refusal::InvalidSyntax(syntax)),
        Some(Argument { kind: ArgumentKind::Word, .. }) if typed.contains(char::is_whitespace) => {
            Err(Refusal::InvalidSyntax(syntax))
        }
        _ => Ok(typed),
    }
}

fn argument_suggestions(arguments: Arguments, typed: &[&str]) -> Vec<&'static str> {
    match arguments {
        Arguments::One(Argument { kind: ArgumentKind::Words(words), .. }) => {
            words.iter().copied().filter(|word| !typed.contains(word)).collect()
        }
        Arguments::Subcommands(subcommands) if typed.is_empty() => subcommands.iter().map(|(name, _)| *name).collect(),
        _ => Vec::new(),
    }
}

/// Every way to use a command.
fn overloads(command: &GeyserCommand) -> Vec<CommandOverloadData> {
    let names = command.names().map(str::to_owned).collect();
    let literal = |name: &str, names: Vec<String>| CommandParamData {
        name: name.to_owned(),
        enum_data: Some(Arc::new(CommandEnumData::hard_enum(name, names))),
        ..Default::default()
    };
    let argument = |argument: Argument| CommandParamData {
        name: argument.name.to_owned(),
        optional: !argument.required,
        param_type: match argument.kind {
            ArgumentKind::Words(_) => param::TEXT,
            ArgumentKind::Word | ArgumentKind::Text => param::STRING,
        },
        ..Default::default()
    };
    let command_name = literal(&command.name, names);
    let ways: Vec<Vec<CommandParamData>> = match command.arguments {
        Arguments::None => vec![vec![]],
        Arguments::One(only) => vec![vec![argument(only)]],
        Arguments::Subcommands(subcommands) => {
            let mut subcommands = subcommands.to_vec();
            subcommands.sort_unstable_by_key(|(name, _)| *name);
            let way = |(name, following): (&str, Option<Argument>)| {
                std::iter::once(literal(name, vec![name.to_owned()])).chain(following.map(argument)).collect()
            };
            subcommands.into_iter().map(way).collect()
        }
    };
    ways.into_iter()
        .map(|way| CommandOverloadData {
            chaining: false,
            parameters: std::iter::once(command_name.clone()).chain(way).collect(),
        })
        .collect()
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
