//! Event for when a Geyser session disconnects
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionDisconnectEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionDisconnectEvent.java

use crate::connection::GeyserConnection;
use crate::Event;

/// Called when a Geyser session disconnects
///
/// Ported from: org/geysermc/geyser/api/event/bedrock/SessionDisconnectEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionDisconnectEvent.java
pub struct SessionDisconnectEvent {
    connection: Box<dyn GeyserConnection>,
    disconnect_reason: String,
}

impl SessionDisconnectEvent {
    /// Create a new session disconnect event
    ///
    /// # Parameters
    /// - `connection`: The connection that disconnected
    /// - `reason`: The disconnect reason
    pub fn new(connection: Box<dyn GeyserConnection>, reason: String) -> Self {
        Self {
            connection,
            disconnect_reason: reason,
        }
    }

    /// Gets the disconnect reason
    ///
    /// # Returns
    /// The reason for the disconnect
    pub fn disconnect_reason(&self) -> &str {
        &self.disconnect_reason
    }

    /// Sets the disconnect message shown to the Bedrock client
    ///
    /// # Parameters
    /// - `disconnect_reason`: The reason for the disconnect
    pub fn set_disconnect_reason(&mut self, disconnect_reason: String) {
        self.disconnect_reason = disconnect_reason;
    }

    /// Get the connection
    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }
}

impl Event for SessionDisconnectEvent {}
