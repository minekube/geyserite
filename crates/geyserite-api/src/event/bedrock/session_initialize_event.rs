//! Fired when Geyser starts a session for a new Bedrock client
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionInitializeEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionInitializeEvent.java

use crate::connection::GeyserConnection;
use crate::Event;

/// Fired when Geyser starts a session for a new Bedrock client
pub struct SessionInitializeEvent {
    connection: Box<dyn GeyserConnection>,
}

impl SessionInitializeEvent {
    pub fn new(connection: Box<dyn GeyserConnection>) -> Self {
        Self { connection }
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }
}

impl Event for SessionInitializeEvent {}
