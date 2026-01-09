//! Command types and traits
//!
//! Ported from: org/geysermc/geyser/api/command/Command.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/command/Command.java

use crate::util::TriState;

/// Represents a command
///
/// Ported from: org/geysermc/geyser/api/command/Command.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/command/Command.java
pub trait Command: Send + Sync {
    /// Gets the command name
    fn name(&self) -> &str;

    /// Gets the command description
    fn description(&self) -> &str;

    /// Gets the permission node associated with this command
    fn permission(&self) -> &str;

    /// Gets the aliases for this command
    fn aliases(&self) -> &[String];

    /// Returns true if this command can only be used by players
    fn is_player_only(&self) -> bool;

    /// Returns true if this command can only be used by Bedrock players
    fn is_bedrock_only(&self) -> bool;
}

/// Command data structure
#[derive(Debug, Clone)]
pub struct CommandData {
    /// The command name
    pub name: String,
    /// The command description
    pub description: String,
    /// The permission node
    pub permission: String,
    /// The default permission state
    pub permission_default: TriState,
    /// Command aliases
    pub aliases: Vec<String>,
    /// Whether this command is player-only
    pub player_only: bool,
    /// Whether this command is Bedrock-only
    pub bedrock_only: bool,
}

impl CommandData {
    /// Create a new command data
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
            permission: String::new(),
            permission_default: TriState::NotSet,
            aliases: Vec::new(),
            player_only: false,
            bedrock_only: false,
        }
    }
}

impl Command for CommandData {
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
        &self.aliases
    }

    fn is_player_only(&self) -> bool {
        self.player_only
    }

    fn is_bedrock_only(&self) -> bool {
        self.bedrock_only
    }
}

/// Builder for commands
#[derive(Debug, Default)]
pub struct CommandBuilder {
    name: Option<String>,
    description: Option<String>,
    permission: Option<String>,
    permission_default: TriState,
    aliases: Vec<String>,
    player_only: bool,
    bedrock_only: bool,
}

impl CommandBuilder {
    /// Create a new command builder
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the command name
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Set the command description
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Set the permission node
    pub fn permission(mut self, permission: impl Into<String>) -> Self {
        self.permission = Some(permission.into());
        self
    }

    /// Set the permission with default value
    pub fn permission_with_default(mut self, permission: impl Into<String>, default: TriState) -> Self {
        self.permission = Some(permission.into());
        self.permission_default = default;
        self
    }

    /// Add an alias
    pub fn alias(mut self, alias: impl Into<String>) -> Self {
        self.aliases.push(alias.into());
        self
    }

    /// Set all aliases
    pub fn aliases(mut self, aliases: Vec<String>) -> Self {
        self.aliases = aliases;
        self
    }

    /// Set player-only mode
    pub fn player_only(mut self, player_only: bool) -> Self {
        self.player_only = player_only;
        self
    }

    /// Set Bedrock-only mode
    pub fn bedrock_only(mut self, bedrock_only: bool) -> Self {
        self.bedrock_only = bedrock_only;
        self
    }

    /// Build the command
    pub fn build(self) -> Option<CommandData> {
        Some(CommandData {
            name: self.name?,
            description: self.description.unwrap_or_default(),
            permission: self.permission.unwrap_or_default(),
            permission_default: self.permission_default,
            aliases: self.aliases,
            player_only: self.player_only,
            bedrock_only: self.bedrock_only,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_command_builder() {
        let cmd = CommandBuilder::new()
            .name("test")
            .description("A test command")
            .permission("geyser.test")
            .alias("t")
            .build()
            .unwrap();

        assert_eq!(cmd.name(), "test");
        assert_eq!(cmd.description(), "A test command");
        assert_eq!(cmd.permission(), "geyser.test");
        assert_eq!(cmd.aliases(), &["t".to_string()]);
    }
}
