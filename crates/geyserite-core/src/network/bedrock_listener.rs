//! Bedrock listener configuration
//!
//! Ported from: org/geysermc/geyser/api/network/BedrockListener.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/network/BedrockListener.java
//!
//! Defines the interface for the Bedrock Edition network listener.

/// Bedrock listener trait
///
/// Handles connection configuration for Minecraft Bedrock Edition clients.
pub trait BedrockListener: Send + Sync {
    /// Get the address used for listening for Bedrock connections
    fn address(&self) -> &str;

    /// Get the port used for listening for Bedrock connections
    fn port(&self) -> u16;

    /// Get the broadcast port sent to Bedrock clients with the MOTD
    ///
    /// This is the port that Bedrock clients will connect with.
    /// It usually does not differ from the listening port.
    fn broadcast_port(&self) -> u16 {
        self.port()
    }

    /// Get the primary MOTD shown to Bedrock players
    ///
    /// This is the first line that will be displayed.
    fn primary_motd(&self) -> &str;

    /// Get the secondary MOTD shown to Bedrock players
    ///
    /// This is the second line that will be displayed.
    fn secondary_motd(&self) -> &str;

    /// Get the server name sent to Bedrock clients
    fn server_name(&self) -> &str;
}

/// Simple implementation of BedrockListener
#[derive(Debug, Clone)]
pub struct SimpleBedrockListener {
    /// Listening address
    pub address: String,
    /// Listening port
    pub port: u16,
    /// Broadcast port (usually same as port)
    pub broadcast_port: u16,
    /// Primary MOTD
    pub primary_motd: String,
    /// Secondary MOTD
    pub secondary_motd: String,
    /// Server name
    pub server_name: String,
}

impl SimpleBedrockListener {
    /// Create a new simple bedrock listener
    pub fn new(
        address: impl Into<String>,
        port: u16,
        primary_motd: impl Into<String>,
        secondary_motd: impl Into<String>,
        server_name: impl Into<String>,
    ) -> Self {
        Self {
            address: address.into(),
            port,
            broadcast_port: port,
            primary_motd: primary_motd.into(),
            secondary_motd: secondary_motd.into(),
            server_name: server_name.into(),
        }
    }

    /// Create with custom broadcast port
    pub fn with_broadcast_port(mut self, broadcast_port: u16) -> Self {
        self.broadcast_port = broadcast_port;
        self
    }
}

impl Default for SimpleBedrockListener {
    fn default() -> Self {
        Self {
            address: "0.0.0.0".to_string(),
            port: 19132,
            broadcast_port: 19132,
            primary_motd: "Geyserite Server".to_string(),
            secondary_motd: "Minecraft Server".to_string(),
            server_name: "Geyserite".to_string(),
        }
    }
}

impl BedrockListener for SimpleBedrockListener {
    fn address(&self) -> &str {
        &self.address
    }

    fn port(&self) -> u16 {
        self.port
    }

    fn broadcast_port(&self) -> u16 {
        self.broadcast_port
    }

    fn primary_motd(&self) -> &str {
        &self.primary_motd
    }

    fn secondary_motd(&self) -> &str {
        &self.secondary_motd
    }

    fn server_name(&self) -> &str {
        &self.server_name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_listener() {
        let listener = SimpleBedrockListener::new(
            "0.0.0.0",
            19132,
            "My Server",
            "Powered by Geyserite",
            "MyServer",
        );

        assert_eq!(listener.address(), "0.0.0.0");
        assert_eq!(listener.port(), 19132);
        assert_eq!(listener.broadcast_port(), 19132);
        assert_eq!(listener.primary_motd(), "My Server");
    }

    #[test]
    fn test_broadcast_port() {
        let listener = SimpleBedrockListener::default()
            .with_broadcast_port(25565);

        assert_eq!(listener.port(), 19132);
        assert_eq!(listener.broadcast_port(), 25565);
    }

    #[test]
    fn test_default_listener() {
        let listener = SimpleBedrockListener::default();
        assert_eq!(listener.port(), 19132);
        assert_eq!(listener.server_name(), "Geyserite");
    }
}
