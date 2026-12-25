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

    /// Create a new server transfer event with simple parameters
    ///
    /// This constructor uses a dummy connection internally. It exists for cases where
    /// only the transfer destination is needed, such as when creating events in contexts
    /// where the full connection object is not available.
    ///
    /// # Parameters
    /// - `host`: The Java server host to transfer to
    /// - `port`: The Java server port to transfer to
    pub fn new_simple(host: String, port: i32) -> Self {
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
            host,
            port,
            bedrock_host: None,
            bedrock_port: -1,
            cookies: HashMap::new(),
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
    /// - `host`: The server address (cannot be empty)
    ///
    /// # Panics
    /// Panics if the host is empty
    pub fn set_bedrock_host(&mut self, host: String) {
        if host.is_empty() {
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
