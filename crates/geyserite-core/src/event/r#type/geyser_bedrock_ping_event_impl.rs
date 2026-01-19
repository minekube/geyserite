//! Bedrock ping event implementation
//!
//! Ported from: org/geysermc/geyser/event/type/GeyserBedrockPingEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/event/type/GeyserBedrockPingEventImpl.java

use std::net::SocketAddr;

/// Server pong response data for Bedrock ping events
pub struct BedrockPong {
    motd: String,
    sub_motd: String,
    player_count: i32,
    maximum_player_count: i32,
}

impl BedrockPong {
    pub fn motd(&self) -> &str {
        &self.motd
    }

    pub fn set_motd(&mut self, motd: String) {
        self.motd = motd;
    }

    pub fn sub_motd(&self) -> &str {
        &self.sub_motd
    }

    pub fn set_sub_motd(&mut self, sub_motd: String) {
        self.sub_motd = sub_motd;
    }

    pub fn player_count(&self) -> i32 {
        self.player_count
    }

    pub fn set_player_count(&mut self, count: i32) {
        self.player_count = count;
    }

    pub fn maximum_player_count(&self) -> i32 {
        self.maximum_player_count
    }

    pub fn set_maximum_player_count(&mut self, max: i32) {
        self.maximum_player_count = max;
    }
}

/// Geyser bedrock ping event implementation
pub struct GeyserBedrockPingEventImpl {
    address: SocketAddr,
    pong: BedrockPong,
}

impl GeyserBedrockPingEventImpl {
    /// Creates a new bedrock ping event
    pub fn new(pong: BedrockPong, address: SocketAddr) -> Self {
        Self { address, pong }
    }

    /// Sets the primary MOTD
    pub fn set_primary_motd(&mut self, primary: String) {
        self.pong.set_motd(primary);
    }

    /// Sets the secondary MOTD
    pub fn set_secondary_motd(&mut self, secondary: String) {
        self.pong.set_sub_motd(secondary);
    }

    /// Sets the player count
    pub fn set_player_count(&mut self, count: i32) {
        if count < 0 {
            panic!("Player count cannot be below 0");
        }
        self.pong.set_player_count(count);
    }

    /// Sets the max player count
    pub fn set_max_player_count(&mut self, max: i32) {
        if max < 1 {
            panic!("Max player count cannot be below 1");
        }
        self.pong.set_maximum_player_count(max);
    }

    /// Gets the primary MOTD
    pub fn primary_motd(&self) -> &str {
        self.pong.motd()
    }

    /// Gets the secondary MOTD
    pub fn secondary_motd(&self) -> &str {
        self.pong.sub_motd()
    }

    /// Gets the player count
    pub fn player_count(&self) -> i32 {
        self.pong.player_count()
    }

    /// Gets the max player count
    pub fn max_player_count(&self) -> i32 {
        self.pong.maximum_player_count()
    }

    /// Gets the address
    pub fn address(&self) -> SocketAddr {
        self.address
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn test_bedrock_ping_event() {
        let pong = BedrockPong {
            motd: "Test Server".to_string(),
            sub_motd: "Subtitle".to_string(),
            player_count: 5,
            maximum_player_count: 20,
        };

        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let mut event = GeyserBedrockPingEventImpl::new(pong, addr);

        assert_eq!(event.primary_motd(), "Test Server");
        assert_eq!(event.secondary_motd(), "Subtitle");
        assert_eq!(event.player_count(), 5);
        assert_eq!(event.max_player_count(), 20);

        event.set_primary_motd("New MOTD".to_string());
        assert_eq!(event.primary_motd(), "New MOTD");

        event.set_player_count(10);
        assert_eq!(event.player_count(), 10);
    }

    #[test]
    #[should_panic(expected = "Player count cannot be below 0")]
    fn test_negative_player_count() {
        let pong = BedrockPong {
            motd: String::new(),
            sub_motd: String::new(),
            player_count: 0,
            maximum_player_count: 20,
        };

        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let mut event = GeyserBedrockPingEventImpl::new(pong, addr);
        event.set_player_count(-1);
    }

    #[test]
    #[should_panic(expected = "Max player count cannot be below 1")]
    fn test_invalid_max_player_count() {
        let pong = BedrockPong {
            motd: String::new(),
            sub_motd: String::new(),
            player_count: 0,
            maximum_player_count: 20,
        };

        let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)), 19132);
        let mut event = GeyserBedrockPingEventImpl::new(pong, addr);
        event.set_max_player_count(0);
    }
}
