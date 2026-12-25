//! Fired when a player is on the Java server and ready to play
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionJoinEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionJoinEvent.java

use crate::connection::GeyserConnection;
use crate::Event;

/// Fired when a player is on the Java server and ready to play
pub struct SessionJoinEvent {
    connection: Box<dyn GeyserConnection>,
}

impl SessionJoinEvent {
    pub fn new(connection: Box<dyn GeyserConnection>) -> Self {
        Self { connection }
    }

    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }
}

impl Event for SessionJoinEvent {}
