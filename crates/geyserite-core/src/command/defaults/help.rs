//! Help command
//!
//! Ported from: org/geysermc/geyser/command/defaults/HelpCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/HelpCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::command::CommandRegistry;
use crate::text::GeyserLocale;

/// Help command - displays available commands
pub struct HelpCommand;

impl HelpCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for HelpCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for HelpCommand {
    fn name(&self) -> &str {
        "help"
    }

    fn description(&self) -> &str {
        "geyser.commands.help.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.help"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::True)
    }

    fn aliases(&self) -> &[&str] {
        &["?"]
    }

    fn execute(&self, source: &dyn GeyserCommandSource, _args: &[&str]) {
        let locale = source.locale();

        // Header
        let header =
            GeyserLocale::get_player_locale_string("geyser.commands.help.header", &locale, &[]);
        source.send_message(&header);

        // Get commands from a fresh registry (contains all built-in commands)
        // This matches Java Geyser's pattern where commands access Geyser.getInstance()
        let registry = CommandRegistry::new();

        for cmd in registry.commands() {
            // Skip if it's us (help command)
            if cmd.name() == "help" {
                continue;
            }

            // Skip if player doesn't have permission
            if !source.has_permission(cmd.permission()) {
                continue;
            }

            // Skip bedrock-only commands if not a bedrock player
            if cmd.is_bedrock_only() && source.connection().is_none() {
                continue;
            }

            let description =
                GeyserLocale::get_player_locale_string(cmd.description(), &locale, &[]);
            let message = format!(
                "\u{00a7}e/{} {}\u{00a7}f: {}",
                cmd.root_command(),
                cmd.name(),
                description
            );
            source.send_message(&message);
        }
    }
}
