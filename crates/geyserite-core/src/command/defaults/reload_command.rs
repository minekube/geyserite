//! Reload command - reloads Geyser configuration
//!
//! Ported from: org/geysermc/geyser/command/defaults/ReloadCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/ReloadCommand.java

use crate::command::{GeyserCommand, GeyserCommandSource};
use crate::geyser::Geyser;
use crate::text::GeyserLocale;
use std::time::Duration;

/// Command to reload Geyser configuration
///
/// Disconnects all players and reloads the configuration from disk.
pub struct ReloadCommand {
    geyser: Geyser,
    name: String,
    description: String,
    permission: String,
}

impl ReloadCommand {
    /// Creates a new reload command
    ///
    /// # Arguments
    /// * `geyser` - The Geyser instance
    /// * `name` - Command name
    /// * `description` - Command description
    /// * `permission` - Required permission node
    pub fn new(geyser: Geyser, name: String, description: String, permission: String) -> Self {
        Self {
            geyser,
            name,
            description,
            permission,
        }
    }
}

impl GeyserCommand for ReloadCommand {
    fn execute(&self, source: &dyn GeyserCommandSource, _args: &[&str]) {
        // Notify the command source
        let message = GeyserLocale::get_player_locale_string(
            "geyser.commands.reload.message",
            &source.locale(),
            &[],
        );
        source.send_message(&message);

        // Disconnect all sessions with a reload message, then schedule reload
        let session_manager = self.geyser.session_manager().clone();

        // Schedule the reload after a tiny delay to ensure players are kicked
        // FIXME: Without this wait, players don't get kicked - same issue on shutdown
        // Note: In the original Java, this uses GeyserImpl.scheduledThread()
        // We use tokio::spawn with a delay instead
        tokio::spawn(async move {
            session_manager.disconnect_all("geyser.commands.reload.kick").await;
            tokio::time::sleep(Duration::from_millis(10)).await;
            // Access global Geyser instance for reload
            crate::geyser::Geyser::instance().reload_geyser();
        });
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn permission(&self) -> &str {
        &self.permission
    }

    fn aliases(&self) -> &[&str] {
        &[]
    }
}

#[cfg(test)]
mod tests {
    

    #[test]
    fn test_reload_command_creation() {
        // TODO: Create a mock Geyser instance for testing
    }
}
