//! Statistics command
//!
//! Ported from: org/geysermc/geyser/command/defaults/StatisticsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/StatisticsCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;

/// Statistics command - requests player statistics from the server
pub struct StatisticsCommand;

impl StatisticsCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for StatisticsCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for StatisticsCommand {
    fn name(&self) -> &str {
        "statistics"
    }

    fn description(&self) -> &str {
        "geyser.commands.statistics.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.statistics"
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
            // Set waiting for statistics flag and send request
            session.set_waiting_for_statistics(true);
            session.request_statistics();
        }
    }
}
