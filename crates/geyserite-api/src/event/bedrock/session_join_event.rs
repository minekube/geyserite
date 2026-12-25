//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionJoinEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionJoinEvent.java

use crate::connection::GeyserConnection;
use crate::event::connection::ConnectionEvent;
use crate::event::Event;

/// Called when a player is in the world of the Java server, and sees it.
pub struct SessionJoinEvent(ConnectionEvent);

impl Event for SessionJoinEvent {}

impl SessionJoinEvent {
    pub fn new(connection: Box<dyn GeyserConnection>) -> Self {
        Self(ConnectionEvent::new(connection))
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        self.0.connection()
    }
}
