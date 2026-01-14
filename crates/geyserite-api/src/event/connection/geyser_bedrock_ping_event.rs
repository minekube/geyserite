//! Geyser Bedrock ping event
//!
//! Ported from: org/geysermc/geyser/api/event/connection/GeyserBedrockPingEvent.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/connection/GeyserBedrockPingEvent.java

use std::net::SocketAddr;

/// Called whenever Geyser gets pinged by a Bedrock client
///
/// This event allows you to modify/obtain the MOTD, maximum player count, and current
/// number of players online. Geyser will reply to the client with the information
/// provided in this event.
pub struct GeyserBedrockPingEvent {
    /// The primary MOTD (message of the day)
    primary_motd: Option<String>,

    /// The secondary MOTD (only used for LAN game entry)
    secondary_motd: Option<String>,

    /// Number of players currently online
    player_count: i32,

    /// Maximum number of players that can join
    max_player_count: i32,

    /// The address of the client pinging us
    address: SocketAddr,
}

impl GeyserBedrockPingEvent {
    /// Creates a new Bedrock ping event
    ///
    /// # Arguments
    /// * `address` - The address of the client pinging us
    /// * `player_count` - Number of players currently online
    /// * `max_player_count` - Maximum number of players that can join
    pub fn new(address: SocketAddr, player_count: i32, max_player_count: i32) -> Self {
        Self {
            primary_motd: None,
            secondary_motd: None,
            player_count,
            max_player_count,
            address,
        }
    }

    /// Sets the primary MOTD
    ///
    /// # Arguments
    /// * `primary` - The string to set as the primary MOTD
    pub fn set_primary_motd(&mut self, primary: String) {
        self.primary_motd = Some(primary);
    }

    /// Sets the secondary MOTD
    ///
    /// Note: the secondary MOTD is only used for the LAN game entry.
    ///
    /// # Arguments
    /// * `secondary` - The string to set as the secondary MOTD
    pub fn set_secondary_motd(&mut self, secondary: String) {
        self.secondary_motd = Some(secondary);
    }

    /// Sets how many players are currently online
    ///
    /// # Arguments
    /// * `count` - The number to set (cannot be below 0)
    pub fn set_player_count(&mut self, count: i32) {
        self.player_count = count.max(0);
    }

    /// Sets the maximum number of players that can join this server
    ///
    /// # Arguments
    /// * `max` - The number to set (cannot be below 1)
    pub fn set_max_player_count(&mut self, max: i32) {
        self.max_player_count = max.max(1);
    }

    /// Gets the primary MOTD
    ///
    /// # Returns
    /// The primary MOTD string, or `None` if not set
    pub fn primary_motd(&self) -> Option<&str> {
        self.primary_motd.as_deref()
    }

    /// Gets the secondary MOTD
    ///
    /// # Returns
    /// The secondary MOTD string, or `None` if not set
    pub fn secondary_motd(&self) -> Option<&str> {
        self.secondary_motd.as_deref()
    }

    /// Gets the current number of players
    ///
    /// # Returns
    /// Number of players online
    pub fn player_count(&self) -> i32 {
        self.player_count
    }

    /// Gets the maximum number of players that can join this server
    ///
    /// # Returns
    /// Maximum number of players that can join
    pub fn max_player_count(&self) -> i32 {
        self.max_player_count
    }

    /// Gets the address of the client pinging us
    ///
    /// # Returns
    /// The socket address of the client
    pub fn address(&self) -> SocketAddr {
        self.address
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn test_ping_event_creation() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let event = GeyserBedrockPingEvent::new(addr, 10, 100);

        assert_eq!(event.address(), addr);
        assert_eq!(event.player_count(), 10);
        assert_eq!(event.max_player_count(), 100);
        assert!(event.primary_motd().is_none());
        assert!(event.secondary_motd().is_none());
    }

    #[test]
    fn test_motd_setters() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let mut event = GeyserBedrockPingEvent::new(addr, 0, 20);

        event.set_primary_motd("Test Server".to_string());
        event.set_secondary_motd("Powered by Geyserite".to_string());

        assert_eq!(event.primary_motd(), Some("Test Server"));
        assert_eq!(event.secondary_motd(), Some("Powered by Geyserite"));
    }

    #[test]
    fn test_player_count_constraints() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let mut event = GeyserBedrockPingEvent::new(addr, 0, 20);

        // Negative player count should be clamped to 0
        event.set_player_count(-5);
        assert_eq!(event.player_count(), 0);

        // Valid player count
        event.set_player_count(15);
        assert_eq!(event.player_count(), 15);
    }

    #[test]
    fn test_max_player_count_constraints() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let mut event = GeyserBedrockPingEvent::new(addr, 0, 20);

        // Max below 1 should be clamped to 1
        event.set_max_player_count(0);
        assert_eq!(event.max_player_count(), 1);

        event.set_max_player_count(-10);
        assert_eq!(event.max_player_count(), 1);

        // Valid max
        event.set_max_player_count(100);
        assert_eq!(event.max_player_count(), 100);
    }
}
