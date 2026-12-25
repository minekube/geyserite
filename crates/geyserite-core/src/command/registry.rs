//! Command registry
//!
//! Ported from: org/geysermc/geyser/command/CommandRegistry.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/CommandRegistry.java
//!
//! Registers and manages all Geyser commands.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use bedrock_protocol_rs::packet::{
    CommandData, CommandEnumData, CommandOverloadData, CommandParamData,
};
use parking_lot::RwLock;

use super::defaults;
use super::geyser_command::{GeyserCommand, TriState, DEFAULT_ROOT_COMMAND};
use super::source::{CommandSource, GeyserCommandSource};
use crate::session::GeyserSession;
use crate::text::GeyserLocale;
use crate::translator::protocol::bedrock::command_request::SessionCommandSource;
use crate::translator::protocol::java::commands::{aliases, not_cheat};

/// Root permission for all Geyser commands
pub const GEYSER_ROOT_PERMISSION: &str = "geyser.command";

/// Registry for Geyser commands
pub struct CommandRegistry {
    /// Map of command name -> command
    commands: RwLock<HashMap<String, Arc<dyn GeyserCommand>>>,

    /// Permission defaults
    permission_defaults: RwLock<HashMap<String, TriState>>,
}

impl CommandRegistry {
    /// Create a new command registry with built-in commands
    pub fn new() -> Self {
        let registry = Self {
            commands: RwLock::new(HashMap::new()),
            permission_defaults: RwLock::new(HashMap::new()),
        };

        // Register built-in commands
        registry.register_builtin_commands();

        registry
    }

    /// Register built-in Geyser commands
    fn register_builtin_commands(&self) {
        // Collect commands first so we can register help with the command list
        let commands: Vec<Arc<dyn GeyserCommand>> = vec![
            Arc::new(defaults::PingCommand::new()),
            Arc::new(defaults::OffhandCommand::new()),
            Arc::new(defaults::StatisticsCommand::new()),
            Arc::new(defaults::SettingsCommand::new()),
            Arc::new(defaults::VersionCommand::new()),
            Arc::new(defaults::AdvancementsCommand::new()),
            Arc::new(defaults::AdvancedTooltipsCommand::new()),
            Arc::new(defaults::CustomOptionsCommand::new()),
            Arc::new(defaults::QuickActionsCommand::new()),
            Arc::new(defaults::GameruleCommand::new()),
        ];

        for cmd in commands {
            self.register(cmd);
        }

        // Register help command last so it can see all other commands
        self.register(Arc::new(defaults::HelpCommand::new()));
    }

    /// Register a command
    pub fn register(&self, command: Arc<dyn GeyserCommand>) {
        let name = command.name().to_string();

        tracing::debug!(
            "Registered command: {} {}",
            command.root_command(),
            command.name()
        );

        // Register permission default
        let permission = command.permission();
        if !permission.is_empty() {
            if let Some(default) = command.permission_default() {
                self.permission_defaults
                    .write()
                    .insert(permission.to_string(), default);
            }
        }

        // Register command and aliases
        let mut commands = self.commands.write();
        commands.insert(name.clone(), Arc::clone(&command));

        for alias in command.aliases() {
            commands.insert(alias.to_string(), Arc::clone(&command));
        }
    }

    /// Get a command by name
    pub fn get(&self, name: &str) -> Option<Arc<dyn GeyserCommand>> {
        self.commands.read().get(name).cloned()
    }

    /// Get all registered commands (without aliases)
    pub fn commands(&self) -> Vec<Arc<dyn GeyserCommand>> {
        let commands = self.commands.read();
        let mut seen = std::collections::HashSet::new();
        let mut result = Vec::new();

        for (name, cmd) in commands.iter() {
            // Only include if the name matches the command's canonical name
            if name == cmd.name() && seen.insert(cmd.name().to_string()) {
                result.push(Arc::clone(cmd));
            }
        }

        result.sort_by(|a, b| a.name().cmp(b.name()));
        result
    }

    /// Check if a source has permission for a command
    pub fn has_permission(&self, source: &dyn GeyserCommandSource, permission: &str) -> bool {
        if permission.is_empty() {
            return true;
        }
        source.has_permission(permission)
    }

    /// Run a command
    ///
    /// The command string should be in the format "geyser <subcommand> [args...]"
    pub fn run_command(&self, source: &dyn GeyserCommandSource, command: &str) {
        let parts: Vec<&str> = command.split_whitespace().collect();

        if parts.is_empty() {
            return;
        }

        // Check if it's a geyser command
        if !parts[0].eq_ignore_ascii_case(DEFAULT_ROOT_COMMAND) {
            return;
        }

        // If just "geyser", show help
        if parts.len() == 1 {
            if let Some(help) = self.get("help") {
                help.execute(source, &[]);
            }
            return;
        }

        // Get the subcommand
        let subcommand_name = parts[1];
        let args: Vec<&str> = if parts.len() > 2 {
            parts[2..].to_vec()
        } else {
            Vec::new()
        };

        if let Some(cmd) = self.get(subcommand_name) {
            // Check permissions
            if !self.has_permission(source, cmd.permission()) {
                source.send_locale_string("geyser.commands.no_permission");
                return;
            }

            // Check player-only
            if cmd.is_player_only() && source.connection().is_none() {
                source.send_locale_string("geyser.commands.player_only");
                return;
            }

            // Execute the command
            cmd.execute(source, &args);
        } else {
            // Unknown command - show help
            source.send_locale_string_args("geyser.commands.unknown", &[subcommand_name]);
        }
    }

    /// Get command suggestions for tab completion
    pub fn get_suggestions(&self, source: &dyn GeyserCommandSource, input: &str) -> Vec<String> {
        let parts: Vec<&str> = input.split_whitespace().collect();

        if parts.is_empty() || (parts.len() == 1 && !input.ends_with(' ')) {
            // Suggest the root command
            return vec![DEFAULT_ROOT_COMMAND.to_string()];
        }

        // Check if it's a geyser command
        if !parts[0].eq_ignore_ascii_case(DEFAULT_ROOT_COMMAND) {
            return Vec::new();
        }

        if parts.len() == 1 || (parts.len() == 2 && !input.ends_with(' ')) {
            // Suggest subcommands
            let prefix = if parts.len() == 2 {
                parts[1].to_lowercase()
            } else {
                String::new()
            };

            return self
                .commands()
                .iter()
                .filter(|cmd| {
                    cmd.name().to_lowercase().starts_with(&prefix)
                        && self.has_permission(source, cmd.permission())
                })
                .map(|cmd| cmd.name().to_string())
                .collect();
        }

        // No additional suggestions available
        Vec::new()
    }

    /// Adds Geyser's own commands to the ones of the server.
    ///
    /// Ported from: `CommandRegistry.export(GeyserSession, List<CommandData>, Set<String>)`.
    pub fn export(
        &self,
        session: &GeyserSession,
        bedrock_commands: &mut Vec<CommandData>,
        known_aliases: &mut HashSet<String>,
    ) {
        let source = SessionCommandSource { session };
        if !known_aliases.insert(DEFAULT_ROOT_COMMAND.to_string()) {
            // The server already defined the command
            return;
        }

        let overloads = self
            .commands()
            .iter()
            .filter(|command| source.has_permission(command.permission()))
            .map(|command| {
                let names = std::iter::once(command.name())
                    .chain(command.aliases().iter().copied())
                    .map(str::to_string)
                    .collect();
                CommandOverloadData {
                    chaining: false,
                    parameters: vec![CommandParamData {
                        name: command.name().to_string(),
                        enum_data: Some(CommandEnumData::hard_enum(command.name(), names)),
                        ..Default::default()
                    }],
                }
            })
            .collect();
        bedrock_commands.push(CommandData {
            name: DEFAULT_ROOT_COMMAND.to_string(),
            flags: not_cheat(),
            aliases: Some(aliases(DEFAULT_ROOT_COMMAND, &[DEFAULT_ROOT_COMMAND.to_string()])),
            overloads,
            ..Default::default()
        });
    }

    /// Get the description of a root command
    pub fn description(&self, command: &str, locale: &str) -> String {
        if command == DEFAULT_ROOT_COMMAND {
            return GeyserLocale::get_player_locale_string(
                "geyser.command.root.geyser",
                locale,
                &[],
            );
        }
        String::new()
    }
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::new()
    }
}
