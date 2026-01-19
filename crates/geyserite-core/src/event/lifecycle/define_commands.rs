//! Command definition event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCommandsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCommandsEvent.java
//!
//! Impl ported from: org/geysermc/geyser/event/type/GeyserDefineCommandsEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/GeyserDefineCommandsEventImpl.java

use geyserite_api::event::Event;
use std::collections::HashMap;
use std::sync::Arc;

// Command trait is defined in geyserite-core as it's part of the command system implementation.
// In Java, Command is in the API package, but in Rust it's in core with the command system.
use crate::command::api::Command;

/// Called when commands are defined within Geyser.
///
/// This event allows you to register new commands using the `register()` method
/// and retrieve the default commands defined.
pub trait GeyserDefineCommandsEvent: Event {
    /// Registers the given Command into the Geyser command manager
    fn register(&mut self, command: Arc<dyn Command>);

    /// Gets all the registered built-in Commands
    ///
    /// Returns all the registered built-in commands as an unmodifiable map
    fn commands(&self) -> &HashMap<String, Arc<dyn Command>>;
}

/// Base implementation of GeyserDefineCommandsEvent
///
/// This abstract implementation provides the command storage and retrieval.
/// Subclasses must implement the register() method.
pub struct GeyserDefineCommandsEventImpl {
    /// Built-in commands (unmodifiable)
    commands: HashMap<String, Arc<dyn Command>>,
}

impl GeyserDefineCommandsEventImpl {
    /// Create a new define commands event with the given built-in commands
    pub fn new(commands: HashMap<String, Arc<dyn Command>>) -> Self {
        Self { commands }
    }

    /// Get a reference to the commands map
    pub fn commands(&self) -> &HashMap<String, Arc<dyn Command>> {
        &self.commands
    }
}

impl Event for GeyserDefineCommandsEventImpl {}

impl GeyserDefineCommandsEvent for GeyserDefineCommandsEventImpl {
    fn register(&mut self, _: Arc<dyn Command>) {
        // Base implementation does nothing - subclasses should override
        // In Java this is abstract, but in Rust we provide a default no-op
    }

    fn commands(&self) -> &HashMap<String, Arc<dyn Command>> {
        &self.commands
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::api::Command;

    // Mock command for testing
    struct MockCommand {
        name: String,
        description: String,
    }

    impl Command for MockCommand {
        fn name(&self) -> &str {
            &self.name
        }

        fn description(&self) -> &str {
            &self.description
        }

        fn permission(&self) -> &str {
            ""
        }

        fn aliases(&self) -> &[String] {
            &[]
        }

        fn is_player_only(&self) -> bool {
            false
        }

        fn is_bedrock_only(&self) -> bool {
            false
        }
    }

    #[test]
    fn test_event_creation() {
        let mut commands = HashMap::new();
        commands.insert(
            "test".to_string(),
            Arc::new(MockCommand {
                name: "test".to_string(),
                description: "Test command".to_string(),
            }) as Arc<dyn Command>,
        );

        let event = GeyserDefineCommandsEventImpl::new(commands);
        assert_eq!(event.commands().len(), 1);
        assert!(event.commands().contains_key("test"));
    }

    #[test]
    fn test_commands_retrieval() {
        let mut commands = HashMap::new();
        commands.insert(
            "help".to_string(),
            Arc::new(MockCommand {
                name: "help".to_string(),
                description: "Help command".to_string(),
            }) as Arc<dyn Command>,
        );
        commands.insert(
            "version".to_string(),
            Arc::new(MockCommand {
                name: "version".to_string(),
                description: "Version command".to_string(),
            }) as Arc<dyn Command>,
        );

        let event = GeyserDefineCommandsEventImpl::new(commands);
        let cmds = event.commands();

        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds.get("help").unwrap().name(), "help");
        assert_eq!(cmds.get("version").unwrap().name(), "version");
    }

    #[test]
    fn test_register_noop() {
        let mut commands = HashMap::new();
        commands.insert(
            "test".to_string(),
            Arc::new(MockCommand {
                name: "test".to_string(),
                description: "Test".to_string(),
            }) as Arc<dyn Command>,
        );

        let mut event = GeyserDefineCommandsEventImpl::new(commands);

        // Register should be a no-op in base implementation
        let new_command = Arc::new(MockCommand {
            name: "new".to_string(),
            description: "New command".to_string(),
        }) as Arc<dyn Command>;

        event.register(new_command);

        // Commands should still only have the original command
        assert_eq!(event.commands().len(), 1);
    }
}
