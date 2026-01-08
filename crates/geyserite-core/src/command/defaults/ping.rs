//! Ping command
//!
//! Ported from: org/geysermc/geyser/command/defaults/PingCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/PingCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::text::GeyserLocale;

/// Ping command - shows player's ping to the server
pub struct PingCommand;

impl PingCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for PingCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for PingCommand {
    fn name(&self) -> &str {
        "ping"
    }

    fn description(&self) -> &str {
        "geyser.commands.ping.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.ping"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::True)
    }

    fn is_player_only(&self) -> bool {
        true
    }

    fn is_bedrock_only(&self) -> bool {
        true
    }

    fn execute(&self, source: &dyn GeyserCommandSource, _args: &[&str]) {
        if let Some(session) = source.connection() {
            let ping = session.ping();
            let locale = source.locale();
            let message = GeyserLocale::get_player_locale_string(
                "geyser.commands.ping.message",
                &locale,
                &[&ping.to_string()],
            );
            source.send_message(&message);
        }
    }
}
