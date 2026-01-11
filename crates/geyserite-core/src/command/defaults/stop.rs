//! Stop command
//!
//! Ported from: org/geysermc/geyser/command/defaults/StopCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/StopCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;

/// Stop command - shuts down the Geyser instance
///
/// Ported from: org/geysermc/geyser/command/defaults/StopCommand.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/StopCommand.java
pub struct StopCommand;

impl StopCommand {
    pub fn new() -> Self {
        Self
    }
}

impl Default for StopCommand {
    fn default() -> Self {
        Self::new()
    }
}

impl GeyserCommand for StopCommand {
    fn name(&self) -> &str {
        "stop"
    }

    fn description(&self) -> &str {
        "geyser.commands.stop.desc"
    }

    fn permission(&self) -> &str {
        "geyser.command.stop"
    }

    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::NotSet)
    }

    fn aliases(&self) -> &[&str] {
        &["shutdown"]
    }

    fn execute(&self, _source: &dyn GeyserCommandSource, _args: &[&str]) {
        // TODO: Shutdown the Geyser instance - requires GeyserImpl integration
        // In Java: geyser.getBootstrap().onGeyserShutdown()
        std::process::exit(0);
    }
}
