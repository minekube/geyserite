//! Event for when the Java server requests a transfer
//!
//! Ported from: org/geysermc/geyser/api/event/java/ServerTransferEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/java/ServerTransferEvent.java

use std::collections::HashMap;

use crate::connection::GeyserConnection;
use crate::Event;

/// Fired when the Java server sends a transfer request to a different Java server.
/// Geyser Extensions can listen to this event and set a target server ip/port for Bedrock players to be transferred to.
///
/// Ported from: org/geysermc/geyser/api/event/java/ServerTransferEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/java/ServerTransferEvent.java
pub struct ServerTransferEvent {
    connection: Box<dyn GeyserConnection>,
    host: String,
    port: i32,
    bedrock_host: Option<String>,
    bedrock_port: i32,
    cookies: HashMap<String, Vec<u8>>,
}

impl ServerTransferEvent {
    /// Create a new server transfer event
    ///
    /// # Parameters
    /// - `connection`: The connection being transferred
    /// - `host`: The Java server host to transfer to
    /// - `port`: The Java server port to transfer to
    /// - `cookies`: The session cookies
    pub fn new(
        connection: Box<dyn GeyserConnection>,
        host: String,
        port: i32,
        cookies: HashMap<String, Vec<u8>>,
    ) -> Self {
        Self {
            connection,
            host,
            port,
            bedrock_host: None,
            bedrock_port: -1,
            cookies,
        }
    }

    /// The host that the Java server requests a transfer to
    ///
    /// # Returns
    /// The host
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The port that the Java server requests a transfer to
    ///
    /// # Returns
    /// The port
    pub fn port(&self) -> i32 {
        self.port
    }

    /// The host that the Bedrock player should try and connect to.
    /// If this is not set, the Bedrock player will just be disconnected.
    ///
    /// # Returns
    /// The host where the Bedrock client will be transferred to, or None if not set
    pub fn bedrock_host(&self) -> Option<&str> {
        self.bedrock_host.as_deref()
    }

    /// The port that the Bedrock player should try and connect to.
    /// If this is not set, the Bedrock player will just be disconnected.
    ///
    /// # Returns
    /// The port where the Bedrock client will be transferred to, or -1 if not set
    pub fn bedrock_port(&self) -> i32 {
        self.bedrock_port
    }

    /// Sets the host for the Bedrock player to be transferred to
    ///
    /// # Parameters
    /// - `host`: The server address (cannot be blank)
    ///
    /// # Panics
    /// Panics if the host is blank
    pub fn set_bedrock_host(&mut self, host: String) {
        if host.trim().is_empty() {
            panic!("Server address cannot be null or blank");
        }
        self.bedrock_host = Some(host);
    }

    /// Sets the port for the Bedrock player to be transferred to
    ///
    /// # Parameters
    /// - `port`: The server port (must be between 0 and 65535)
    ///
    /// # Panics
    /// Panics if the port is out of range
    pub fn set_bedrock_port(&mut self, port: i32) {
        if !(0..=65535).contains(&port) {
            panic!("Server port must be between 0 and 65535, was {port}");
        }
        self.bedrock_port = port;
    }

    /// Gets a map of the sessions current cookies
    ///
    /// # Returns
    /// The connection's cookies
    pub fn cookies(&self) -> &HashMap<String, Vec<u8>> {
        &self.cookies
    }

    /// Get the connection
    pub fn connection(&self) -> &dyn GeyserConnection {
        &*self.connection
    }
}

impl Event for ServerTransferEvent {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockConnection;

    fn event() -> ServerTransferEvent {
        ServerTransferEvent::new(Box::new(MockConnection), "java".to_owned(), 25565, HashMap::new())
    }

    #[test]
    fn the_bedrock_host_is_kept() {
        let mut event = event();
        event.set_bedrock_host("bedrock".to_owned());
        assert_eq!(event.bedrock_host.as_deref(), Some("bedrock"));
    }

    #[test]
    #[should_panic = "null or blank"]
    fn a_blank_bedrock_host_is_refused() {
        event().set_bedrock_host(" \t".to_owned());
    }
}
