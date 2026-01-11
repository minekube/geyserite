//! Connection events
//!
//! Ported from: org/geysermc/geyser/api/event/connection/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/event/connection
//!
//! Also includes:
//! - org/geysermc/geyser/api/event/connection/ConnectionEvent.java
//! - org/geysermc/geyser/api/event/connection/GeyserBedrockPingEvent.java

use std::net::SocketAddr;

/// Base trait for events that contain a connection
///
/// Ported from: org/geysermc/geyser/api/event/connection/ConnectionEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/connection/ConnectionEvent.java
pub trait ConnectionEvent {
    /// Get the connection ID associated with this event
    fn connection_id(&self) -> u64;
}

/// Connection request event
///
/// Ported from: org/geysermc/geyser/api/event/connection/ConnectionRequestEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/connection/ConnectionRequestEvent.java
///
/// Called when a client attempts to connect before the connection is accepted.
#[derive(Debug, Clone)]
pub struct ConnectionRequestEvent {
    /// Whether the event is cancelled
    cancelled: bool,
    /// Client IP address
    ip: SocketAddr,
    /// Proxy IP address (if behind a proxy)
    proxy_ip: Option<SocketAddr>,
}

impl ConnectionRequestEvent {
    /// Create a new connection request event
    pub fn new(ip: SocketAddr, proxy_ip: Option<SocketAddr>) -> Self {
        Self {
            cancelled: false,
            ip,
            proxy_ip,
        }
    }

    /// Get the client IP address
    pub fn ip(&self) -> SocketAddr {
        self.ip
    }

    /// Get the proxy IP address (if any)
    pub fn proxy_ip(&self) -> Option<SocketAddr> {
        self.proxy_ip
    }

    /// Check if the event is cancelled
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    /// Set whether the event is cancelled
    pub fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

/// Event trait for cancellable events
pub trait Cancellable {
    /// Check if cancelled
    fn is_cancelled(&self) -> bool;
    /// Set cancelled state
    fn set_cancelled(&mut self, cancelled: bool);
}

impl Cancellable for ConnectionRequestEvent {
    fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    fn set_cancelled(&mut self, cancelled: bool) {
        self.cancelled = cancelled;
    }
}

impl geyserite_api::Event for ConnectionRequestEvent {}

/// Base connection event data
#[derive(Debug, Clone)]
pub struct ConnectionEventData {
    /// Session ID (placeholder - would be actual connection in real impl)
    pub session_id: u64,
}

impl ConnectionEventData {
    /// Create new connection event data
    pub fn new(session_id: u64) -> Self {
        Self { session_id }
    }
}

impl ConnectionEvent for ConnectionEventData {
    fn connection_id(&self) -> u64 {
        self.session_id
    }
}

/// Event fired when a Bedrock client pings the server
///
/// Ported from: org/geysermc/geyser/api/event/connection/GeyserBedrockPingEvent.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/connection/GeyserBedrockPingEvent.java
pub trait BedrockPingEvent {
    /// Set the primary MOTD
    fn set_primary_motd(&mut self, motd: String);

    /// Set the secondary MOTD (used for LAN game entry)
    fn set_secondary_motd(&mut self, motd: String);

    /// Set the player count
    fn set_player_count(&mut self, count: u32);

    /// Set the max player count
    fn set_max_player_count(&mut self, max: u32);

    /// Get the primary MOTD
    fn primary_motd(&self) -> Option<&str>;

    /// Get the secondary MOTD
    fn secondary_motd(&self) -> Option<&str>;

    /// Get the player count
    fn player_count(&self) -> u32;

    /// Get the max player count
    fn max_player_count(&self) -> u32;

    /// Get the client address
    fn address(&self) -> &SocketAddr;
}

/// Bedrock ping event data
#[derive(Debug, Clone)]
pub struct BedrockPingEventData {
    /// Primary MOTD
    primary_motd: Option<String>,
    /// Secondary MOTD
    secondary_motd: Option<String>,
    /// Player count
    player_count: u32,
    /// Max player count
    max_player_count: u32,
    /// Client address
    address: SocketAddr,
}

impl BedrockPingEventData {
    /// Create new ping event data
    pub fn new(address: SocketAddr, player_count: u32, max_player_count: u32) -> Self {
        Self {
            primary_motd: None,
            secondary_motd: None,
            player_count,
            max_player_count,
            address,
        }
    }
}

impl BedrockPingEvent for BedrockPingEventData {
    fn set_primary_motd(&mut self, motd: String) {
        self.primary_motd = Some(motd);
    }

    fn set_secondary_motd(&mut self, motd: String) {
        self.secondary_motd = Some(motd);
    }

    fn set_player_count(&mut self, count: u32) {
        self.player_count = count;
    }

    fn set_max_player_count(&mut self, max: u32) {
        self.max_player_count = max;
    }

    fn primary_motd(&self) -> Option<&str> {
        self.primary_motd.as_deref()
    }

    fn secondary_motd(&self) -> Option<&str> {
        self.secondary_motd.as_deref()
    }

    fn player_count(&self) -> u32 {
        self.player_count
    }

    fn max_player_count(&self) -> u32 {
        self.max_player_count
    }

    fn address(&self) -> &SocketAddr {
        &self.address
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn test_connection_request_event() {
        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1)), 19132);
        let mut event = ConnectionRequestEvent::new(addr, None);

        assert_eq!(event.ip(), addr);
        assert!(event.proxy_ip().is_none());
        assert!(!event.is_cancelled());

        event.set_cancelled(true);
        assert!(event.is_cancelled());
    }

    #[test]
    fn test_with_proxy() {
        let client = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1)), 19132);
        let proxy = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 25565);
        let event = ConnectionRequestEvent::new(client, Some(proxy));

        assert_eq!(event.proxy_ip(), Some(proxy));
    }
}
