//! Configuration types and loading
//!
//! Ported from: org/geysermc/geyser/configuration/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/configuration

use serde::{Deserialize, Serialize};
use geyserite_api::{BedrockListener, RemoteServer, AuthType};
use std::net::SocketAddr;

/// Main Geyser configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeyserConfig {
    /// Bedrock listener configuration
    pub bedrock: BedrockListener,
    /// Remote Java server configuration
    pub remote: RemoteServer,
    /// Gameplay options
    pub gameplay: GameplayConfig,
    /// Advanced options
    pub advanced: AdvancedConfig,
}

impl Default for GeyserConfig {
    fn default() -> Self {
        Self {
            bedrock: BedrockListener::default(),
            remote: RemoteServer::default(),
            gameplay: GameplayConfig::default(),
            advanced: AdvancedConfig::default(),
        }
    }
}

/// Gameplay configuration options
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GameplayConfig {
    /// Allow third-party capes
    pub allow_third_party_capes: bool,
    /// Allow third-party ears
    pub allow_third_party_ears: bool,
    /// Show coordinates in F3
    pub show_coordinates: bool,
    /// Disable Bedrock scaffolding safety
    pub disable_bedrock_scaffolding: bool,
    /// Forward player ping to Java server (enables accurate latency display)
    pub forward_player_ping: bool,
    /// Enable command suggestions/autocomplete from Java server
    pub command_suggestions: bool,
}

impl Default for GameplayConfig {
    fn default() -> Self {
        Self {
            allow_third_party_capes: true,
            allow_third_party_ears: true,
            show_coordinates: true,
            disable_bedrock_scaffolding: false,
            forward_player_ping: true,
            command_suggestions: true,
        }
    }
}

/// Advanced configuration options
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvancedConfig {
    /// Enable debug mode
    pub debug_mode: bool,
    /// Maximum players
    pub max_players: u32,
    /// Scoreboard packet threshold
    pub scoreboard_packet_threshold: u32,
    /// Enable packet dumping
    pub dump_packets: bool,
}

impl Default for AdvancedConfig {
    fn default() -> Self {
        Self {
            debug_mode: false,
            max_players: 100,
            scoreboard_packet_threshold: 20,
            dump_packets: false,
        }
    }
}

impl GeyserConfig {
    /// Load configuration from a YAML file
    pub fn load_from_file(path: &std::path::Path) -> anyhow::Result<Self> {
        let contents = std::fs::read_to_string(path)?;
        let config: Self = serde_yaml::from_str(&contents)?;
        Ok(config)
    }

    /// Save configuration to a YAML file
    pub fn save_to_file(&self, path: &std::path::Path) -> anyhow::Result<()> {
        let contents = serde_yaml::to_string(self)?;
        std::fs::write(path, contents)?;
        Ok(())
    }
}
