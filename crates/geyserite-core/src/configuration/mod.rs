//! Configuration trait definitions
//!
//! Ported from: org/geysermc/geyser/configuration/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/core/src/main/java/org/geysermc/geyser/configuration

pub mod config_loader;
pub mod geyser_plugin_config;
pub mod geyser_remote_config;

pub use geyser_plugin_config::{GeyserPluginConfig, IntegratedJavaConfig, PluginMotdConfig};
pub use geyser_remote_config::{GeyserRemoteConfig, RemoteConfig};

/// Main Geyser configuration struct (stub)
pub struct GeyserConfiguration {
    gameplay: GameplayConfiguration,
    advanced: AdvancedConfiguration,
}

impl GeyserConfiguration {
    /// Creates a new stub configuration
    pub fn new() -> Self {
        Self {
            gameplay: GameplayConfiguration::default(),
            advanced: AdvancedConfiguration::default(),
        }
    }

    /// Get gameplay configuration
    pub fn gameplay(&self) -> &GameplayConfiguration {
        &self.gameplay
    }

    /// Get advanced configuration
    pub fn advanced(&self) -> &AdvancedConfiguration {
        &self.advanced
    }
}

impl Default for GeyserConfiguration {
    fn default() -> Self {
        Self::new()
    }
}

/// Gameplay configuration options
#[derive(Debug, Clone, Default)]
pub struct GameplayConfiguration {
    enable_integrated_pack: bool,
}

impl GameplayConfiguration {
    /// Whether the integrated resource pack is enabled
    pub fn enable_integrated_pack(&self) -> bool {
        self.enable_integrated_pack
    }
}

/// Advanced configuration options
#[derive(Debug, Clone, Default)]
pub struct AdvancedConfiguration {
    cache_images: i32,
    resource_pack_urls: Vec<String>,
}

impl AdvancedConfiguration {
    /// Get the cache images setting
    pub fn cache_images(&self) -> i32 {
        self.cache_images
    }

    /// Get the resource pack URLs
    pub fn resource_pack_urls(&self) -> &[String] {
        &self.resource_pack_urls
    }
}

/// Base trait for Geyser configuration
pub trait GeyserConfig {
    /// Returns the Java server configuration
    fn java(&self) -> &dyn JavaConfig;

    /// Returns the MOTD configuration
    fn motd(&self) -> &dyn MotdConfig;
}

/// Java server configuration trait
pub trait JavaConfig {
    /// The address of the Java server
    fn address(&self) -> &str;

    /// The port of the Java server
    fn port(&self) -> u16;

    /// Whether to forward hostname
    fn forward_hostname(&self) -> bool;
}

/// MOTD configuration trait
pub trait MotdConfig {
    /// Primary MOTD line
    fn primary_motd(&self) -> &str;

    /// Secondary MOTD line
    fn secondary_motd(&self) -> &str;

    /// How often to ping the Java server to refresh MOTD, in seconds
    fn ping_passthrough_interval(&self) -> i32;
}
