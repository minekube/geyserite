//! Geyser command base trait
//!
//! Ported from: org/geysermc/geyser/command/GeyserCommand.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/command/GeyserCommand.java
//!
//! Base trait for all Geyser commands.

use super::source::GeyserCommandSource;

/// Default root command for Geyser commands
pub const DEFAULT_ROOT_COMMAND: &str = "geyser";

/// Permission default value
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriState {
    /// Permission is granted by default
    True,
    /// Permission is denied by default
    False,
    /// Permission is not set (inherit from parent)
    NotSet,
}

/// Base trait for all Geyser commands
pub trait GeyserCommand: Send + Sync {
    /// The name of the command (the second literal after the root command)
    fn name(&self) -> &str;

    /// Description of the command - will be translated via locale
    fn description(&self) -> &str;

    /// Permission required to run this command (empty string = no permission required)
    fn permission(&self) -> &str;

    /// Default value for the permission
    fn permission_default(&self) -> Option<TriState> {
        Some(TriState::True)
    }

    /// Whether this command can only be run by players (not console)
    fn is_player_only(&self) -> bool {
        false
    }

    /// Whether this command can only be run by Bedrock players
    fn is_bedrock_only(&self) -> bool {
        false
    }

    /// Command aliases
    fn aliases(&self) -> &[&str] {
        &[]
    }

    /// The root command (default is "geyser")
    fn root_command(&self) -> &str {
        DEFAULT_ROOT_COMMAND
    }

    /// Execute the command
    fn execute(&self, source: &dyn GeyserCommandSource, args: &[&str]);
}

/// Helper struct for building commands with standard fields
pub struct CommandInfo {
    pub name: String,
    pub description: String,
    pub permission: String,
    pub permission_default: Option<TriState>,
    pub player_only: bool,
    pub bedrock_only: bool,
    pub aliases: Vec<&'static str>,
}

impl CommandInfo {
    pub fn new(name: &str, description: &str, permission: &str) -> Self {
        Self {
            name: name.to_string(),
            description: description.to_string(),
            permission: permission.to_string(),
            permission_default: Some(TriState::True),
            player_only: false,
            bedrock_only: false,
            aliases: Vec::new(),
        }
    }

    pub fn player_only(mut self) -> Self {
        self.player_only = true;
        self
    }

    pub fn bedrock_only(mut self) -> Self {
        self.player_only = true;
        self.bedrock_only = true;
        self
    }

    pub fn with_aliases(mut self, aliases: Vec<&'static str>) -> Self {
        self.aliases = aliases;
        self
    }
}
