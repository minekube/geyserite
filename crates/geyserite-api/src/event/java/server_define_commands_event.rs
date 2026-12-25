//! Ported from: org/geysermc/geyser/api/event/java/ServerDefineCommandsEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/java/ServerDefineCommandsEvent.java

use crate::connection::GeyserConnection;
use crate::event::connection::ConnectionEvent;
use crate::event::Event;

/// Called when the Java server tells which commands it has. Without them, a client doesn't suggest
/// anything.
pub struct ServerDefineCommandsEvent {
    connection: ConnectionEvent,
    commands: Vec<CommandInfo>,
    cancelled: bool,
}

/// One command, or several with the same arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandInfo {
    pub name: String,
    pub description: String,
}

impl Event for ServerDefineCommandsEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }
}

impl ServerDefineCommandsEvent {
    pub fn new(connection: Box<dyn GeyserConnection>, commands: Vec<CommandInfo>) -> Self {
        Self { connection: ConnectionEvent::new(connection), commands, cancelled: false }
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        self.connection.connection()
    }

    pub fn commands(&self) -> &[CommandInfo] {
        &self.commands
    }

    /// Hides the commands this returns `false` for. None can be added.
    pub fn retain(&mut self, keep: impl FnMut(&CommandInfo) -> bool) {
        self.commands.retain(keep);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    /// Sends no commands at all.
    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}
