//! Session accept code of conduct event
//!
//! Ported from: org/geysermc/geyser/api/event/bedrock/SessionAcceptCodeOfConductEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/bedrock/SessionAcceptCodeOfConductEvent.java

use crate::connection::GeyserConnection;
use crate::event::connection::ConnectionEvent;
use crate::Event;

/// Fired when a player accepts a code of conduct sent by the Java server
///
/// API users can listen to this event to store the acceptance in a cache, and tell Geyser
/// not to do so.
///
/// Java clients cache acceptance locally, but bedrock clients don't. Normally Geyser uses
/// a simple JSON file to implement this, but an alternative solution may be preferred when
/// using multiple Geyser instances. Such a solution can be implemented through this event
/// and ServerCodeOfConductEvent.
pub struct SessionAcceptCodeOfConductEvent {
    /// Base connection event data
    connection_event: ConnectionEvent,

    /// The code of conduct sent by the server
    code_of_conduct: String,

    /// Whether Geyser should skip saving acceptance to its cache
    skip_saving: bool,
}

impl SessionAcceptCodeOfConductEvent {
    /// Creates a new session accept code of conduct event
    ///
    /// # Arguments
    /// * `connection` - The Geyser connection
    /// * `code_of_conduct` - The code of conduct sent by the server
    pub fn new(connection: Box<dyn GeyserConnection>, code_of_conduct: String) -> Self {
        Self {
            connection_event: ConnectionEvent::new(connection),
            code_of_conduct,
            skip_saving: false,
        }
    }

    /// Gets the code of conduct sent by the server
    ///
    /// # Returns
    /// The code of conduct text
    pub fn code_of_conduct(&self) -> &str {
        &self.code_of_conduct
    }

    /// Checks if Geyser should skip saving the acceptance
    ///
    /// Returns `true` if Geyser should not save the acceptance of the code of conduct
    /// in its own cache (through a JSON file), because it was saved elsewhere
    ///
    /// # Returns
    /// `true` if saving should be skipped
    pub fn should_skip_saving(&self) -> bool {
        self.skip_saving
    }

    /// Sets that Geyser should skip saving the acceptance
    ///
    /// Call this to indicate that the acceptance was handled externally and
    /// Geyser should not save it to its own cache.
    pub fn skip_saving(&mut self) {
        self.skip_saving = true;
    }

    /// Gets the connection associated with this event
    ///
    /// # Returns
    /// Reference to the Geyser connection
    pub fn connection(&self) -> &dyn GeyserConnection {
        self.connection_event.connection()
    }
}

impl Event for SessionAcceptCodeOfConductEvent {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connection::GeyserConnection;
    use uuid::Uuid;

    /// Mock connection for testing
    struct MockConnection;

    impl GeyserConnection for MockConnection {
        fn uuid(&self) -> Uuid {
            Uuid::nil()
        }
        fn xuid(&self) -> Option<String> {
            None
        }
        fn name(&self) -> String {
            "test_player".to_owned()
        }
        fn protocol_version(&self) -> i32 {
            0
        }
        fn is_connected(&self) -> bool {
            true
        }
        fn disconnect(&self, _reason: &str) {}
        fn send_message(&self, _message: &str) {}
        fn camera(&self) -> &dyn crate::CameraData {
            unreachable!("no test needs the camera")
        }
        fn entities(&self) -> &dyn crate::EntityData {
            unreachable!("no test needs entities")
        }

        fn network(&self) -> &dyn crate::network::Network {
            unimplemented!("these events send nothing")
        }
    }

    #[test]
    fn test_default_skip_saving() {
        let event = SessionAcceptCodeOfConductEvent::new(
            Box::new(MockConnection),
            "Test code of conduct".to_string(),
        );

        // By default, skip_saving should be false
        assert!(!event.should_skip_saving());
        assert_eq!(event.code_of_conduct(), "Test code of conduct");
    }

    #[test]
    fn test_skip_saving() {
        let mut event = SessionAcceptCodeOfConductEvent::new(
            Box::new(MockConnection),
            "Test code of conduct".to_string(),
        );

        event.skip_saving();
        assert!(event.should_skip_saving());
    }
}
