//! Server code of conduct event
//!
//! Ported from: org/geysermc/geyser/api/event/java/ServerCodeOfConductEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/java/ServerCodeOfConductEvent.java

use crate::connection::GeyserConnection;
use crate::event::connection::ConnectionEvent;
use crate::Event;

/// Fired when the Java server sends a code of conduct during the configuration phase
///
/// API users can listen to this event and tell Geyser the player has accepted the code of
/// conduct before, which will result in the code of conduct not being shown to the player.
///
/// Java clients cache this locally, but bedrock clients don't. Normally Geyser uses
/// a simple JSON file to implement this, but an alternative solution may be preferred when
/// using multiple Geyser instances. Such a solution can be implemented through this event
/// and SessionAcceptCodeOfConductEvent.
pub struct ServerCodeOfConductEvent {
    /// Base connection event data
    connection_event: ConnectionEvent,

    /// The code of conduct sent by the server
    code_of_conduct: String,

    /// Whether the player has already accepted this code of conduct
    has_accepted: bool,
}

impl ServerCodeOfConductEvent {
    /// Creates a new server code of conduct event
    ///
    /// # Arguments
    /// * `connection` - The Geyser connection
    /// * `code_of_conduct` - The code of conduct sent by the server
    pub fn new(connection: Box<dyn GeyserConnection>, code_of_conduct: String) -> Self {
        Self {
            connection_event: ConnectionEvent::new(connection),
            code_of_conduct,
            has_accepted: false,
        }
    }

    /// Gets the code of conduct sent by the server
    ///
    /// # Returns
    /// The code of conduct text
    pub fn code_of_conduct(&self) -> &str {
        &self.code_of_conduct
    }

    /// Checks if Geyser should not show the code of conduct to the player
    ///
    /// Returns `true` if Geyser should not show the code of conduct to the player,
    /// because they have already accepted it
    ///
    /// # Returns
    /// `true` if the player has already accepted the code of conduct
    pub fn accepted(&self) -> bool {
        self.has_accepted
    }

    /// Sets that the player has already accepted the code of conduct
    ///
    /// Call this to indicate that the acceptance was checked from external cache
    /// and Geyser should not show the code of conduct to the player.
    pub fn accept(&mut self) {
        self.has_accepted = true;
    }

    /// Gets the connection associated with this event
    ///
    /// # Returns
    /// Reference to the Geyser connection
    pub fn connection(&self) -> &dyn GeyserConnection {
        self.connection_event.connection()
    }
}

impl Event for ServerCodeOfConductEvent {}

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
    fn test_default_has_accepted() {
        let event = ServerCodeOfConductEvent::new(
            Box::new(MockConnection),
            "Test code of conduct".to_string(),
        );

        // By default, has_accepted should be false
        assert!(!event.accepted());
        assert_eq!(event.code_of_conduct(), "Test code of conduct");
    }

    #[test]
    fn test_accept() {
        let mut event = ServerCodeOfConductEvent::new(
            Box::new(MockConnection),
            "Test code of conduct".to_string(),
        );

        event.accept();
        assert!(event.accepted());
    }
}
