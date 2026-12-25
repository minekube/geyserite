//! Connection traits and types
//!
//! Ported from: org/geysermc/geyser/api/connection/GeyserConnection.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/connection/GeyserConnection.java

use uuid::Uuid;

use crate::network::Network;

/// Represents a connection to Geyser (a Bedrock client connected through the proxy)
pub trait GeyserConnection: Send + Sync {
    /// Returns the unique identifier of this connection
    fn uuid(&self) -> Uuid;

    /// Returns the Xbox UID (XUID) of the Bedrock player, if available
    fn xuid(&self) -> Option<&str>;

    /// Returns the username of the player
    fn name(&self) -> &str;

    /// Returns the protocol version of the Bedrock client
    fn protocol_version(&self) -> i32;

    /// Returns whether this connection is still active
    fn is_connected(&self) -> bool;

    /// Disconnects this connection with the given reason
    fn disconnect(&self, reason: &str);

    /// Sends a message to this connection
    fn send_message(&self, message: &str);

    /// The network of this connection, to send packets and plugin messages
    fn network(&self) -> &dyn Network;
}
