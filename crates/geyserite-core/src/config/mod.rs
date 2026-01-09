//! Configuration types and loading
//!
//! Ported from: org/geysermc/geyser/configuration/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/configuration

pub mod custom_skulls;

use serde::{Deserialize, Serialize};
use geyserite_api::{BedrockListener, RemoteServer};

pub use custom_skulls::GeyserCustomSkullConfiguration;

/// Authentication type for Java server connections
///
/// Ported from: org/geysermc/geyser/api/network/AuthType.java
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AuthType {
    /// Offline mode - no authentication required
    Offline,
    /// Online mode - requires Xbox Live authentication (default)
    #[default]
    Online,
    /// Floodgate mode - use Floodgate plugin for authentication
    Floodgate,
}

impl AuthType {
    /// Check if this auth type requires Xbox Live authentication
    pub fn requires_xbox_auth(&self) -> bool {
        matches!(self, AuthType::Online)
    }
}

/// Main Geyser configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeyserConfig {
    /// Bedrock listener configuration
    pub bedrock: BedrockListener,
    /// Remote Java server configuration
    pub remote: RemoteServer,
    /// Authentication type for the Java server
    ///
    /// Options:
    /// - "online" (default): Requires Xbox Live authentication
    /// - "offline": No authentication required (for offline-mode Java servers)
    /// - "floodgate": Use Floodgate plugin for authentication
    #[serde(rename = "auth-type")]
    pub auth_type: AuthType,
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
            auth_type: AuthType::default(),
            gameplay: GameplayConfig::default(),
            advanced: AdvancedConfig::default(),
        }
    }
}

/// Cooldown display type options
///
/// Ported from: org/geysermc/geyser/util/CooldownUtils.java
/// Determines how attack cooldown is displayed to Bedrock players.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShowCooldown {
    /// Show cooldown as title text
    #[default]
    Title,
    /// Show cooldown in action bar
    Actionbar,
    /// Disable cooldown display
    Disabled,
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
    /// How to display the attack cooldown indicator to Bedrock players.
    /// Bedrock doesn't natively support the cooldown indicator, so Geyser
    /// emulates it using titles/action bar.
    ///
    /// Options: "title", "actionbar", "disabled"
    #[serde(rename = "show-cooldown")]
    pub show_cooldown: ShowCooldown,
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
            show_cooldown: ShowCooldown::default(),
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
    /// List of Bedrock usernames whose authentication tokens should be saved.
    /// These users will be auto-logged in on subsequent connections.
    ///
    /// Based on Java's savedUserLogins config option.
    #[serde(rename = "saved-user-logins", default)]
    pub saved_user_logins: Vec<String>,
    /// Timeout in seconds for pending Microsoft authentication tasks.
    /// Users can disconnect and reconnect within this time window while
    /// their authentication is pending.
    ///
    /// Based on Java's pendingAuthenticationTimeout config option.
    #[serde(rename = "pending-authentication-timeout", default = "default_pending_auth_timeout")]
    pub pending_authentication_timeout: u32,
}

fn default_pending_auth_timeout() -> u32 {
    120 // Default to 2 minutes, matching Java Geyser
}

impl Default for AdvancedConfig {
    fn default() -> Self {
        Self {
            debug_mode: false,
            max_players: 100,
            scoreboard_packet_threshold: 20,
            dump_packets: false,
            saved_user_logins: Vec::new(),
            pending_authentication_timeout: default_pending_auth_timeout(),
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
