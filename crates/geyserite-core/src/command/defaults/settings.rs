//! Settings command
//!
//! Ported from: org/geysermc/geyser/command/defaults/SettingsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/SettingsCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::util::settings_utils;

/// Settings command - opens the Geyser settings form
pub struct SettingsCommand;

impl SettingsCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SettingsCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for SettingsCommand {
    fn name(&self) -> &str {
        "settings"
    }

    fn description(&self) -> &str {
        "geyser.commands.settings.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.settings"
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
            // Build and send the settings form
            settings_utils::build_and_send_form(&session);
        }
    }
}
