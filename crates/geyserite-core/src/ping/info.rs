//! Ping information structure
//!
//! Ported from: org/geysermc/geyser/ping/GeyserPingInfo.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/GeyserPingInfo.java

use serde::{Deserialize, Serialize};

/// Player count information
///
/// Ported from: org/geysermc/geyser/ping/GeyserPingInfo.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/GeyserPingInfo.java
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Players {
    /// Maximum player count
    pub max: i32,
    /// Current online player count
    pub online: i32,
}

impl Players {
    /// Create new player count info
    pub fn new(max: i32, online: i32) -> Self {
        Self { max, online }
    }
}

/// Server ping information
///
/// Used for legacy ping passthrough.
///
/// Ported from: org/geysermc/geyser/ping/GeyserPingInfo.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/ping/GeyserPingInfo.java
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GeyserPingInfo {
    /// Server description (MOTD)
    #[serde(default)]
    pub description: Option<String>,
    /// Player counts
    pub players: Players,
}

impl GeyserPingInfo {
    /// Create new ping info
    pub fn new(description: Option<String>, players: Players) -> Self {
        Self {
            description,
            players,
        }
    }

    /// Create with description and player counts
    pub fn with_players(description: Option<String>, max_players: i32, online_players: i32) -> Self {
        Self {
            description,
            players: Players::new(max_players, online_players),
        }
    }

    /// Get description as string (returns empty string if None)
    pub fn description_str(&self) -> &str {
        self.description.as_deref().unwrap_or("")
    }

    /// Get max players
    pub fn max_players(&self) -> i32 {
        self.players.max
    }

    /// Get online players
    pub fn online_players(&self) -> i32 {
        self.players.online
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ping_info() {
        let info = GeyserPingInfo::with_players(
            Some("A Minecraft Server".to_string()),
            100,
            50,
        );

        assert_eq!(info.description_str(), "A Minecraft Server");
        assert_eq!(info.max_players(), 100);
        assert_eq!(info.online_players(), 50);
    }

    #[test]
    fn test_json_deserialize() {
        let json = r#"{
            "description": "Test Server",
            "players": {
                "max": 20,
                "online": 5
            }
        }"#;

        let info: GeyserPingInfo = serde_json::from_str(json).unwrap();
        assert_eq!(info.description_str(), "Test Server");
        assert_eq!(info.max_players(), 20);
        assert_eq!(info.online_players(), 5);
    }
}
