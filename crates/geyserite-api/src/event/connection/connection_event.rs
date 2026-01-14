//! Base event type for connection-related events
//!
//! Ported from: org/geysermc/geyser/api/event/connection/ConnectionEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/connection/ConnectionEvent.java

use crate::connection::GeyserConnection;

/// An event that contains a GeyserConnection
///
/// This is the base type for all events that are associated with a specific
/// connection/session.
pub struct ConnectionEvent {
    connection: Box<dyn GeyserConnection>,
}

impl ConnectionEvent {
    /// Creates a new connection event
    ///
    /// # Arguments
    /// * `connection` - The Geyser connection associated with this event
    pub fn new(connection: Box<dyn GeyserConnection>) -> Self {
        Self { connection }
    }

    /// Gets the GeyserConnection associated with this event
    ///
    /// # Returns
    /// Reference to the connection
    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }
}
