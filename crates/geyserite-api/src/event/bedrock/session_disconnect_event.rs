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

    /// Create a new session disconnect event with just a reason
    ///
    /// This constructor uses a dummy connection internally. It exists for cases where
    /// only the disconnect reason is needed, such as when creating events in contexts
    /// where the full connection object is not available.
    ///
    /// # Parameters
    /// - `reason`: The disconnect reason
    pub fn new_simple(reason: String) -> Self {
        use uuid::Uuid;

        // Create a minimal connection implementation
        struct DummyConnection;
        impl GeyserConnection for DummyConnection {
            fn uuid(&self) -> Uuid {
                Uuid::nil()
            }
            fn xuid(&self) -> Option<String> {
                None
            }
            fn name(&self) -> String {
                "".to_owned()
            }
            fn protocol_version(&self) -> i32 {
                0
            }
            fn is_connected(&self) -> bool {
                false
            }
            fn disconnect(&self, _reason: &str) {}
            fn send_message(&self, _message: &str) {}
        }

        Self {
            connection: Box::new(DummyConnection),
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
