//! List command - shows connected players
//!
//! Ported from: org/geysermc/geyser/command/defaults/ListCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/ListCommand.java

use crate::command::{GeyserCommand, GeyserCommandSource};
use crate::geyser::Geyser;
use crate::text::GeyserLocale;

/// Command to list all connected Bedrock players
///
/// Shows the number of online players and their usernames.
pub struct ListCommand {
    geyser: Geyser,
    name: String,
    description: String,
    permission: String,
}

impl ListCommand {
    /// Creates a new list command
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

impl GeyserCommand for ListCommand {
    fn execute(&self, source: &dyn GeyserCommandSource, _args: &[&str]) {
        let session_manager = self.geyser.session_manager();
        let sessions = session_manager.all_sessions();
        let count = sessions.len();

        // Collect all player usernames
        let usernames: Vec<String> = sessions
            .iter()
            .map(|session| session.bedrock_username().to_string())
            .collect();

        let username_list = usernames.join(" ");

        // Format the message using locale
        let message = GeyserLocale::get_player_locale_string(
            "geyser.commands.list.message",
            source.locale(),
            &[&count.to_string(), &username_list],
        );

        source.send_message(&message);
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

    fn aliases(&self) -> Vec<&str> {
        vec![]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_list_command_creation() {
        // TODO: Create a mock Geyser instance for testing
        // For now, just test that the struct can be created
    }
}
