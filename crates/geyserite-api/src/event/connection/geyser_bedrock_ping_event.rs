//! Called whenever Geyser gets pinged.
//!
//! Ported from: org/geysermc/geyser/api/event/connection/GeyserBedrockPingEvent.java
//! Ported from: org/geysermc/geyser/event/type/GeyserBedrockPingEventImpl.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/event/connection/GeyserBedrockPingEvent.java

use std::net::SocketAddr;

use crate::event::Event;

/// What Geyser is about to answer a ping of a Bedrock client with. Listeners can change it.
#[derive(Debug, Clone)]
pub struct GeyserBedrockPingEvent {
    address: SocketAddr,
    primary_motd: String,
    secondary_motd: String,
    player_count: i32,
    max_player_count: i32,
}

impl Event for GeyserBedrockPingEvent {}

impl GeyserBedrockPingEvent {
    pub fn new(
        address: SocketAddr,
        primary_motd: String,
        secondary_motd: String,
        player_count: i32,
        max_player_count: i32,
    ) -> Self {
        Self { address, primary_motd, secondary_motd, player_count, max_player_count }
    }

    /// The address of the client pinging us.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    pub fn primary_motd(&self) -> &str {
        &self.primary_motd
    }

    pub fn set_primary_motd(&mut self, primary: impl Into<String>) {
        self.primary_motd = primary.into();
    }

    /// The second line, which is only used for the LAN game entry.
    pub fn secondary_motd(&self) -> &str {
        &self.secondary_motd
    }

    pub fn set_secondary_motd(&mut self, secondary: impl Into<String>) {
        self.secondary_motd = secondary.into();
    }

    pub fn player_count(&self) -> i32 {
        self.player_count
    }

    /// Sets how many players are online.
    ///
    /// # Panics
    /// If the count is below 0.
    pub fn set_player_count(&mut self, count: i32) {
        assert!(count >= 0, "Player count cannot be below 0");
        self.player_count = count;
    }

    pub fn max_player_count(&self) -> i32 {
        self.max_player_count
    }

    /// Sets how many players can join.
    ///
    /// # Panics
    /// If the count is below 1.
    pub fn set_max_player_count(&mut self, max: i32) {
        assert!(max >= 1, "Max player count cannot be below 1");
        self.max_player_count = max;
    }
}
