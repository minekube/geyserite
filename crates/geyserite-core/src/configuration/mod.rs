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
    // TODO: Add configuration fields
}

impl GeyserConfiguration {
    /// Creates a new stub configuration
    pub fn new() -> Self {
        Self {}
    }
}

impl Default for GeyserConfiguration {
    fn default() -> Self {
        Self::new()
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
