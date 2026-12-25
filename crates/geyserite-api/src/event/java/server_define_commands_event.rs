//! Called when the Java server defines its commands
//!
//! Ported from: org/geysermc/geyser/api/event/java/ServerDefineCommandsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/java/ServerDefineCommandsEvent.java

use crate::connection::GeyserConnection;
use crate::Event;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandInfo {
    pub name: String,
    pub description: String,
}

/// The client doesn't get any commands of the server if this event is cancelled
pub struct ServerDefineCommandsEvent {
    connection: Box<dyn GeyserConnection>,
    commands: Vec<CommandInfo>,
    cancelled: bool,
}

impl ServerDefineCommandsEvent {
    pub fn new(connection: Box<dyn GeyserConnection>, commands: Vec<CommandInfo>) -> Self {
        Self { connection, commands, cancelled: false }
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }

    /// Commands that take the same parameters are one, with the name of the first of them
    pub fn commands(&self) -> &[CommandInfo] {
        &self.commands
    }

    /// Removes all commands that `keep` returns false for
    pub fn retain_commands(&mut self, keep: impl FnMut(&CommandInfo) -> bool) {
        self.commands.retain(keep);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

impl Event for ServerDefineCommandsEvent {}
