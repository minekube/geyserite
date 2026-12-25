//! Configuration types and loading
//!
//! Ported from: org/geysermc/geyser/configuration/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/configuration

pub mod custom_skulls;
mod migrations;

use serde::{Deserialize, Serialize};
use geyserite_api::{BedrockListener, RemoteServer};
use uuid::Uuid;

pub use custom_skulls::GeyserCustomSkullConfiguration;

#[cfg(feature = "packet-capture")]
pub use geyserite_debug::config::CaptureConfig as PacketCaptureConfig;

/// Current config version for migrations
pub const CONFIG_VERSION: i32 = 7;

/// MOTD configuration
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (MotdConfig interface)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MotdConfig {
    /// Primary MOTD line shown to Bedrock clients
    #[serde(rename = "primary-motd")]
    pub primary_motd: String,
    /// Secondary MOTD line shown to Bedrock clients
    #[serde(rename = "secondary-motd")]
    pub secondary_motd: String,
    /// Whether to relay the MOTD from the Java server to Bedrock players
    #[serde(rename = "passthrough-motd")]
    pub passthrough_motd: bool,
    /// Maximum players shown in server list (visual only, only applied if passthrough-motd is false)
    #[serde(rename = "max-players")]
    pub max_players: u32,
    /// Whether to relay player count and max players from Java server
    #[serde(rename = "passthrough-player-counts")]
    pub passthrough_player_counts: bool,
    /// How often to ping the Java server to refresh MOTD and player count (in seconds)
    #[serde(rename = "ping-passthrough-interval")]
    pub ping_passthrough_interval: u32,
}

impl Default for MotdConfig {
    fn default() -> Self {
        Self {
            primary_motd: "Geyser".to_string(),
            secondary_motd: "Another Geyser server.".to_string(),
            passthrough_motd: true,
            max_players: 100,
            passthrough_player_counts: true,
            ping_passthrough_interval: 3,
        }
    }
}

/// Main Geyser configuration
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GeyserConfig {
    /// Bedrock listener configuration
    pub bedrock: BedrockListener,
    /// Remote Java server configuration (called "remote" for consistency with Java edition which uses "java")
    pub remote: RemoteServer,
    /// MOTD settings
    pub motd: MotdConfig,
    /// Gameplay options
    pub gameplay: GameplayConfig,
    /// The default locale if we don't have the one the client requested.
    /// "system" uses the system's language.
    #[serde(rename = "default-locale", default = "default_locale")]
    pub default_locale: String,
    /// Whether player IP addresses will be logged by the server
    #[serde(rename = "log-player-ip-addresses", default = "default_true")]
    pub log_player_ip_addresses: bool,
    /// List of Bedrock usernames whose authentication tokens should be saved for auto-login.
    /// Only for online mode. Tokens stored in saved-refresh-tokens.json.
    #[serde(rename = "saved-user-logins", default)]
    pub saved_user_logins: Vec<String>,
    /// Timeout in seconds for pending Microsoft authentication tasks
    #[serde(rename = "pending-authentication-timeout", default = "default_pending_auth_timeout")]
    pub pending_authentication_timeout: u32,
    /// Whether to alert console/operators about new Geyser versions supporting newer Bedrock versions
    #[serde(rename = "notify-on-new-bedrock-update", default = "default_true")]
    pub notify_on_new_bedrock_update: bool,
    /// Advanced options
    pub advanced: AdvancedConfig,
    /// Enable bStats metrics (anonymous usage statistics)
    #[serde(rename = "enable-metrics", default = "default_true")]
    pub enable_metrics: bool,
    /// bStats metrics UUID (do not modify)
    #[serde(rename = "metrics-uuid", default = "generate_uuid")]
    pub metrics_uuid: Uuid,
    /// Enable debug messages in console
    #[serde(rename = "debug-mode", default)]
    pub debug_mode: bool,
    /// Config version for migrations (do not change)
    #[serde(rename = "config-version", default = "default_config_version")]
    pub config_version: i32,
}

fn default_locale() -> String {
    "system".to_string()
}

/// Serde default-value helper (not a behavioral stub) - intentionally always `true`,
/// matching the field's Java default.
fn default_true() -> bool {
    true
}

fn generate_uuid() -> Uuid {
    Uuid::new_v4()
}

fn default_config_version() -> i32 {
    CONFIG_VERSION
}

impl Default for GeyserConfig {
    fn default() -> Self {
        Self {
            bedrock: BedrockListener::default(),
            remote: RemoteServer::default(),
            motd: MotdConfig::default(),
            gameplay: GameplayConfig::default(),
            default_locale: default_locale(),
            log_player_ip_addresses: true,
            saved_user_logins: Vec::new(),
            pending_authentication_timeout: default_pending_auth_timeout(),
            notify_on_new_bedrock_update: true,
            advanced: AdvancedConfig::default(),
            enable_metrics: true,
            metrics_uuid: generate_uuid(),
            debug_mode: false,
            config_version: CONFIG_VERSION,
        }
    }
}

/// Cooldown display type options
///
/// Ported from: org/geysermc/geyser/util/CooldownUtils.java
/// Determines how attack cooldown is displayed to Bedrock players.
///
/// Config version 7 (GeyserMC/Geyser@850d4deed) renamed `TITLE`/`ACTIONBAR` to
/// `CROSSHAIR`/`HOTBAR` to match the in-game settings labels; the underlying
/// display behavior for each variant is unchanged.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CooldownType {
    /// Show cooldown as title text (crosshair indicator)
    #[default]
    Crosshair,
    /// Show cooldown in the hotbar (action bar)
    Hotbar,
    /// Disable cooldown display
    Disabled,
}

/// Gameplay configuration options
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (GameplayConfig interface)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct GameplayConfig {
    /// The server name shown in the pause menu and settings
    #[serde(rename = "server-name")]
    pub server_name: String,
    /// How to display the attack cooldown indicator to Bedrock players.
    /// Bedrock doesn't natively support the cooldown indicator, so Geyser
    /// emulates it using titles/action bar.
    ///
    /// Options: "crosshair", "hotbar", "disabled"
    #[serde(rename = "cooldown-type")]
    pub cooldown_type: CooldownType,
    /// Whether to remove legacy text formatting codes (section-sign codes) sent by
    /// Bedrock players. Unlike on Java Edition, typing section signs for legacy
    /// color codes is possible on Bedrock Edition.
    #[serde(rename = "block-legacy-codes", default = "default_true")]
    pub block_legacy_codes: bool,
    /// Enable command suggestions/autocomplete from Java server
    #[serde(rename = "command-suggestions")]
    pub command_suggestions: bool,
    /// Show coordinates in F3
    #[serde(rename = "show-coordinates")]
    pub show_coordinates: bool,
    /// Disable Bedrock scaffolding safety
    #[serde(rename = "disable-bedrock-scaffolding", default)]
    pub disable_bedrock_scaffolding: bool,
    /// Workaround for Bedrock's Nether height limit by changing dimension ID to End.
    /// This removes biome-specific fog coloring.
    #[serde(rename = "nether-roof-workaround", default)]
    pub nether_roof_workaround: bool,
    /// Whether to show Bedrock Edition emotes to other Bedrock players
    #[serde(rename = "emotes-enabled")]
    pub emotes_enabled: bool,
    /// Item to use for marking unavailable inventory slots (default: "minecraft:barrier")
    #[serde(rename = "unusable-space-block")]
    pub unusable_space_block: String,
    /// Whether to add items/blocks that don't normally exist in Bedrock Edition.
    /// Disable if using a proxy without "transfer packet" support.
    #[serde(rename = "enable-custom-content")]
    pub enable_custom_content: bool,
    /// Force clients to load all resource packs
    #[serde(rename = "force-resource-packs")]
    pub force_resource_packs: bool,
    /// Whether to automatically serve the required Geyser resource pack to Bedrock players
    #[serde(rename = "enable-integrated-pack")]
    pub enable_integrated_pack: bool,
    /// Forward player ping to Java server (enables accurate latency, may cause timeouts)
    #[serde(rename = "forward-player-ping", default)]
    pub forward_player_ping: bool,
    /// Allow Xbox achievements to be unlocked
    #[serde(rename = "xbox-achievements-enabled", default)]
    pub xbox_achievements_enabled: bool,
    /// Maximum custom skulls to display per player (-1 = unlimited, 0 = disabled)
    #[serde(rename = "max-visible-custom-skulls")]
    pub max_visible_custom_skulls: i32,
    /// Radius in blocks for rendering custom skulls
    #[serde(rename = "custom-skull-render-distance")]
    pub custom_skull_render_distance: i32,
}

impl Default for GameplayConfig {
    fn default() -> Self {
        Self {
            server_name: "Geyser".to_string(),
            cooldown_type: CooldownType::default(),
            block_legacy_codes: true,
            command_suggestions: true,
            show_coordinates: true,
            disable_bedrock_scaffolding: false,
            nether_roof_workaround: false,
            emotes_enabled: true,
            unusable_space_block: "minecraft:barrier".to_string(),
            enable_custom_content: true,
            force_resource_packs: true,
            enable_integrated_pack: true,
            forward_player_ping: false,
            xbox_achievements_enabled: false,
            max_visible_custom_skulls: 128,
            custom_skull_render_distance: 32,
        }
    }
}

/// Advanced Bedrock networking configuration
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (AdvancedBedrockConfig interface)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvancedBedrockConfig {
    /// Port to broadcast in MOTD (0 = use the main port)
    #[serde(rename = "broadcast-port")]
    pub broadcast_port: u16,
    /// Network compression level (-1 to disable, 0-9 for zlib levels)
    #[serde(rename = "compression-level")]
    pub compression_level: i8,
    /// Whether to expect HAPROXY protocol for Bedrock connections
    #[serde(rename = "use-haproxy-protocol", default)]
    pub use_haproxy_protocol: bool,
    /// List of allowed HAPROXY protocol source IPs (empty = no whitelist)
    #[serde(rename = "haproxy-protocol-whitelisted-ips", default)]
    pub haproxy_protocol_whitelisted_ips: Vec<String>,
    /// HTTP proxies in front of built-in signaling. Not supported yet
    #[serde(rename = "signaling-trusted-proxies")]
    pub signaling_trusted_proxies: Vec<String>,
    /// UDP relays in front of the NetherNet port. Not supported yet
    #[serde(rename = "webrtc-proxy-protocol-relays")]
    pub webrtc_proxy_protocol_relays: Vec<String>,
    /// Whether to believe the player address the signaling proxies send. Not supported yet
    #[serde(rename = "prefer-signaling-proxy-address")]
    pub prefer_signaling_proxy_address: bool,
    /// Whether Geyser is behind WaterdogPE, which tells the XUID and address of a player
    #[serde(rename = "use-waterdogpe-forwarding")]
    pub use_waterdogpe_forwarding: bool,
    /// Maximum transmission unit (MTU) for Bedrock packets
    pub mtu: u16,
    /// Whether to validate Bedrock authentication (disable only for proxies like WaterdogPE)
    #[serde(rename = "validate-bedrock-login")]
    pub validate_bedrock_login: bool,
}

impl Default for AdvancedBedrockConfig {
    fn default() -> Self {
        Self {
            broadcast_port: 0,
            compression_level: 6,
            use_haproxy_protocol: false,
            haproxy_protocol_whitelisted_ips: Vec::new(),
            signaling_trusted_proxies: Vec::new(),
            webrtc_proxy_protocol_relays: Vec::new(),
            prefer_signaling_proxy_address: false,
            use_waterdogpe_forwarding: false,
            mtu: 1400,
            validate_bedrock_login: true,
        }
    }
}

/// Advanced Java server connection configuration
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (AdvancedJavaConfig interface)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvancedJavaConfig {
    /// Whether to enable HAPROXY protocol when connecting to Java server
    #[serde(rename = "use-haproxy-protocol", default)]
    pub use_haproxy_protocol: bool,
}

impl Default for AdvancedJavaConfig {
    fn default() -> Self {
        Self {
            use_haproxy_protocol: false,
        }
    }
}

/// Advanced configuration options
///
/// Ported from: org/geysermc/geyser/configuration/GeyserConfig.java (AdvancedConfig interface)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AdvancedConfig {
    /// How many days to cache player skin images (0 = disabled)
    #[serde(rename = "cache-images", default)]
    pub cache_images: u32,
    /// Scoreboard packet threshold before limiting updates to 4/second
    #[serde(rename = "scoreboard-packet-threshold")]
    pub scoreboard_packet_threshold: u32,
    /// Whether to send team names in command suggestions
    #[serde(rename = "add-team-suggestions")]
    pub add_team_suggestions: bool,
    /// List of remote resource pack URLs to send to Bedrock clients
    #[serde(rename = "resource-pack-urls", default)]
    pub resource_pack_urls: Vec<String>,
    /// Path to the shared raw Floodgate AES key file (16, 24, or 32 bytes).
    #[serde(rename = "floodgate-key-file")]
    pub floodgate_key_file: String,
    /// Serves profiles of the processor time and the memory at this port, for tools on this
    /// machine only (0 = off)
    #[serde(rename = "profiling-port")]
    pub profiling_port: u16,
    /// Advanced Java server connection settings
    pub java: AdvancedJavaConfig,
    /// Advanced Bedrock networking settings
    pub bedrock: AdvancedBedrockConfig,
    /// Packet capture configuration (debugging/testing only)
    #[cfg(feature = "packet-capture")]
    #[serde(rename = "packet-capture", default)]
    pub packet_capture: PacketCaptureConfig,
}

impl Default for AdvancedConfig {
    fn default() -> Self {
        Self {
            cache_images: 0,
            scoreboard_packet_threshold: 20,
            add_team_suggestions: true,
            resource_pack_urls: Vec::new(),
            floodgate_key_file: "key.pem".to_string(),
            profiling_port: 0,
            java: AdvancedJavaConfig::default(),
            bedrock: AdvancedBedrockConfig::default(),
            #[cfg(feature = "packet-capture")]
            packet_capture: PacketCaptureConfig::default(),
        }
    }
}

fn default_pending_auth_timeout() -> u32 {
    120 // Default to 2 minutes, matching Java Geyser
}

impl GeyserConfig {
    /// Load configuration from a YAML file
    pub fn load_from_file(path: &std::path::Path) -> anyhow::Result<Self> {
        let contents = std::fs::read_to_string(path)?;
        Self::from_yaml(&contents)
    }

    fn from_yaml(contents: &str) -> anyhow::Result<Self> {
        if let Some(migrated) = migrations::move_raknet_only(contents)? {
            return Ok(serde_yaml::from_value(migrated)?);
        }
        Ok(serde_yaml::from_str(contents)?)
    }

    /// Save configuration to a YAML file
    pub fn save_to_file(&self, path: &std::path::Path) -> anyhow::Result<()> {
        let contents = serde_yaml::to_string(self)?;
        std::fs::write(path, contents)?;
        Ok(())
    }
}
