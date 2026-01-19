//! Stop command
//!
//! Ported from: org/geysermc/geyser/command/defaults/StopCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/StopCommand.java

use crate::command::geyser_command::{GeyserCommand, TriState};
use crate::command::source::GeyserCommandSource;
use crate::geyser::Geyser;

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
        // In Java: geyser.getBootstrap().onGeyserShutdown()
        // In standalone mode, this triggers the shutdown sequence
        //
        // Spawn an async task to perform shutdown gracefully
        tokio::spawn(async move {
            tracing::info!("Shutdown command received, stopping Geyserite...");

            // Shutdown Geyser instance if running
            if let Some(geyser) = Geyser::try_instance() {
                if let Err(e) = geyser.shutdown().await {
                    tracing::error!("Error during Geyser shutdown: {}", e);
                }
            }

            // In standalone mode, we exit the process after shutdown
            // This matches the Java behavior where bootstrap.onGeyserShutdown()
            // ultimately calls System.exit(0)
            tracing::info!("Geyserite shutdown complete, exiting...");
            std::process::exit(0);
        });
    }
}
