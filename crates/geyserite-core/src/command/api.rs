//! Command API types
//!
//! Ported from: org/geysermc/geyser/api/command/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/command

use uuid::Uuid;

/// Tri-state value for permissions
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TriState {
    /// True
    True,
    /// False
    False,
    /// Not set / default
    #[default]
    NotSet,
}

impl TriState {
    /// Convert to Option<bool>
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::True => Some(true),
            Self::False => Some(false),
            Self::NotSet => None,
        }
    }

    /// Create from bool
    pub fn from_bool(value: bool) -> Self {
        if value {
            Self::True
        } else {
            Self::False
        }
    }
}

impl From<bool> for TriState {
    fn from(value: bool) -> Self {
        Self::from_bool(value)
    }
}

/// Command source trait - represents something that can send commands
///
/// Ported from: org/geysermc/geyser/api/command/CommandSource.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/command/CommandSource.java
pub trait CommandSource: Send + Sync {
    /// Get the name of this command source
    fn name(&self) -> &str;

    /// Send a message to this command source
    fn send_message(&self, message: &str);

    /// Send multiple messages
    fn send_messages(&self, messages: &[&str]) {
        for msg in messages {
            self.send_message(msg);
        }
    }

    /// Check if this source is the console
    fn is_console(&self) -> bool;

    /// Get player UUID if this is a player
    fn player_uuid(&self) -> Option<Uuid>;

    /// Get the locale
    fn locale(&self) -> &str;

    /// Check if source has a permission
    fn has_permission(&self, permission: &str) -> bool;
}

/// Command executor trait
///
/// Ported from: org/geysermc/geyser/api/command/CommandExecutor.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/command/CommandExecutor.java
pub trait CommandExecutor<S: CommandSource>: Send + Sync {
    /// Execute the command
    fn execute(&self, source: &S, command: &dyn Command, args: &[&str]);
}

/// Command trait
///
/// Ported from: org/geysermc/geyser/api/command/Command.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/command/Command.java
pub trait Command: Send + Sync {
    /// Get command name
    fn name(&self) -> &str;

    /// Get command description
    fn description(&self) -> &str;

    /// Get permission node
    fn permission(&self) -> &str;

    /// Get command aliases
    fn aliases(&self) -> &[String];

    /// Check if command is player-only
    fn is_player_only(&self) -> bool;

    /// Check if command is Bedrock-only
    fn is_bedrock_only(&self) -> bool;
}

/// Simple command implementation
#[derive(Debug, Clone)]
pub struct SimpleCommand {
    /// Command name
    pub name: String,
    /// Command description
    pub description: String,
    /// Required permission
    pub permission: String,
    /// Command aliases
    pub aliases: Vec<String>,
    /// Player-only flag
    pub player_only: bool,
    /// Bedrock-only flag
    pub bedrock_only: bool,
}

impl SimpleCommand {
    /// Create a new simple command
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: String::new(),
            permission: String::new(),
            aliases: Vec::new(),
            player_only: false,
            bedrock_only: false,
        }
    }

    /// Set description
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }

    /// Set permission
    pub fn with_permission(mut self, perm: impl Into<String>) -> Self {
        self.permission = perm.into();
        self
    }

    /// Add aliases
    pub fn with_aliases(mut self, aliases: Vec<String>) -> Self {
        self.aliases = aliases;
        self
    }

    /// Set player-only
    pub fn player_only(mut self, value: bool) -> Self {
        self.player_only = value;
        self
    }

    /// Set bedrock-only
    pub fn bedrock_only(mut self, value: bool) -> Self {
        self.bedrock_only = value;
        self
    }
}

impl Command for SimpleCommand {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tri_state() {
        assert_eq!(TriState::True.as_bool(), Some(true));
        assert_eq!(TriState::False.as_bool(), Some(false));
        assert_eq!(TriState::NotSet.as_bool(), None);
    }

    #[test]
    fn test_simple_command() {
        let cmd = SimpleCommand::new("test")
            .with_description("Test command")
            .with_permission("geyser.test")
            .with_aliases(vec!["t".to_string()])
            .player_only(true);

        assert_eq!(cmd.name(), "test");
        assert_eq!(cmd.description(), "Test command");
        assert_eq!(cmd.permission(), "geyser.test");
        assert!(cmd.is_player_only());
        assert!(!cmd.is_bedrock_only());
    }
}
