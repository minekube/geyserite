//! Ping passthrough trait for retrieving Java server information
//!
//! Ported from: org/geysermc/geyser/ping/IGeyserPingPassthrough.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/IGeyserPingPassthrough.java

use std::net::SocketAddr;

/// Ping information from the Java server
#[derive(Debug, Clone)]
pub struct PingInfo {
    /// The server MOTD
    pub motd: String,
    /// Current player count
    pub players: i32,
    /// Maximum player count
    pub max_players: i32,
    /// Protocol version
    pub protocol_version: i32,
    /// Version string
    pub version_string: String,
}

/// Trait for retrieving ping information from a Java server
///
/// Implementations ping the Java server to retrieve MOTD, player counts, and version info
/// that can be displayed to Bedrock clients.
///
/// Ported from: org/geysermc/geyser/ping/IGeyserPingPassthrough.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/IGeyserPingPassthrough.java
pub trait IGeyserPingPassthrough: Send + Sync {
    /// Get ping information from the Java server
    ///
    /// # Parameters
    /// - `address`: The socket address to ping
    ///
    /// # Returns
    /// Ping information if successful, None if the ping failed
    fn get_ping_information(&self, address: &SocketAddr) -> Option<PingInfo>;
}
