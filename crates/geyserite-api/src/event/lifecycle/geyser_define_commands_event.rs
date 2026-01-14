//! Geyser define commands event
//!
//! Ported from: org/geysermc/geyser/api/event/lifecycle/GeyserDefineCommandsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/lifecycle/GeyserDefineCommandsEvent.java

use std::collections::HashMap;

/// Called when commands are defined within Geyser
///
/// This event allows you to register new commands using the `register` method
/// and retrieve the default commands defined.
pub trait GeyserDefineCommandsEvent<C> {
    /// Registers the given command into the Geyser command manager
    ///
    /// # Arguments
    /// * `command` - The command to register
    fn register(&mut self, command: C);

    /// Gets all the registered built-in commands
    ///
    /// # Returns
    /// All the registered built-in commands as an unmodifiable map
    fn commands(&self) -> &HashMap<String, C>;
}
