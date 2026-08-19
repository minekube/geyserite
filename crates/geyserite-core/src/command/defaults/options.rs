//! Custom options command
//!
//! Ported from: org/geysermc/geyser/command/defaults/CustomOptionsCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/CustomOptionsCommand.java

use crate::command::{Command, TriState};

/// Custom options command
///
/// Opens the pause screen additions dialog for the session.
///
/// Ported from: org/geysermc/geyser/command/defaults/CustomOptionsCommand.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/defaults/CustomOptionsCommand.java
#[derive(Debug)]
pub struct CustomOptionsCommand {
    /// Command name
    pub name: String,
    /// Command description
    pub description: String,
    /// Required permission
    pub permission: String,
}

impl CustomOptionsCommand {
    /// Create a new custom options command
    pub fn new(name: impl Into<String>, description: impl Into<String>, permission: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            permission: permission.into(),
        }
    }

    /// Get the command name
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Get the command description
    pub fn description(&self) -> &str {
        &self.description
    }

    /// Get the required permission
    pub fn permission(&self) -> &str {
        &self.permission
    }

    /// Check if this command requires a bedrock connection.
    /// Matches Java: `CustomOptionsCommand` constructor passes `bedrockOnly = true`
    /// to `super(...)`.
    pub fn bedrock_only(&self) -> bool {
        true
    }

    /// Check if this command requires the player to be spawned.
    /// Matches Java: `CustomOptionsCommand` constructor passes `playerOnly = true`
    /// to `super(...)`.
    pub fn player_only(&self) -> bool {
        true
    }

    /// Get the default permission state
    pub fn permission_default(&self) -> TriState {
        TriState::True
    }
}

impl Command for CustomOptionsCommand {
    fn name(&self) -> &str {
        &self.name
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn permission(&self) -> &str {
        &self.permission
    }

    fn aliases(&self) -> &[String] {
        &[]
    }

    fn is_player_only(&self) -> bool {
        true
    }

    fn is_bedrock_only(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_custom_options_command() {
        let cmd = CustomOptionsCommand::new(
            "options",
            "Open Geyser options",
            "geyser.command.options",
        );

        assert_eq!(cmd.name(), "options");
        assert!(cmd.bedrock_only());
        assert!(cmd.player_only());
        assert_eq!(cmd.permission_default(), TriState::True);
    }
}
