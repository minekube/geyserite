//! Ping passthrough implementations for retrieving Java server information
//!
//! Ported from: org/geysermc/geyser/ping/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/ping

use serde::{Deserialize, Serialize};
use std::net::SocketAddr;

/// Player count information
///
/// Ported from: org/geysermc/geyser/ping/GeyserPingInfo.Players
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Players {
    /// Maximum players
    pub max: i32,
    /// Online players
    pub online: i32,
}

impl Players {
    pub fn new(max: i32, online: i32) -> Self {
        Self { max, online }
    }
}

/// Ping information from the Java server
///
/// Ported from: org/geysermc/geyser/ping/GeyserPingInfo.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/GeyserPingInfo.java
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PingInfo {
    /// The server MOTD/description (nullable)
    #[serde(default)]
    pub description: Option<String>,
    /// Player count information
    pub players: Players,
}

impl PingInfo {
    pub fn new(description: Option<String>, players: Players) -> Self {
        Self {
            description,
            players,
        }
    }

    pub fn with_player_counts(description: Option<String>, max_players: i32, online_players: i32) -> Self {
        Self {
            description,
            players: Players::new(max_players, online_players),
        }
    }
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
