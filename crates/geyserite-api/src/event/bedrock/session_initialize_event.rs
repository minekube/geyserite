//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionInitializeEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionInitializeEvent.java

use crate::connection::GeyserConnection;
use crate::event::connection::ConnectionEvent;
use crate::event::Event;

/// Called when a client is allowed in, and Geyser knows who it is. It has no connection to the Java
/// server yet.
pub struct SessionInitializeEvent(ConnectionEvent);

impl Event for SessionInitializeEvent {}

impl SessionInitializeEvent {
    pub fn new(connection: Box<dyn GeyserConnection>) -> Self {
        Self(ConnectionEvent::new(connection))
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        self.0.connection()
    }
}
