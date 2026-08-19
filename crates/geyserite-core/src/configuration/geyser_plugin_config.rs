//! Plugin configuration for integrated Geyser
//!
//! Ported from: org/geysermc/geyser/configuration/GeyserPluginConfig.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/GeyserPluginConfig.java

use super::{GeyserConfig, JavaConfig, MotdConfig};

/// Configuration for Geyser when running as a plugin
pub trait GeyserPluginConfig: GeyserConfig {
    /// Returns the integrated Java server configuration
    fn java(&self) -> &dyn IntegratedJavaConfig;

    /// Returns the plugin MOTD configuration
    fn motd(&self) -> &dyn PluginMotdConfig;
}

/// Plugin MOTD configuration
pub trait PluginMotdConfig: MotdConfig {
    /// How often to ping the Java server to refresh MOTD and player count, in seconds.
    ///
    /// Only relevant if integrated-ping-passthrough is disabled.
    fn ping_passthrough_interval(&self) -> i32;
}

/// Integrated Java server configuration
pub trait IntegratedJavaConfig: JavaConfig {
    /// The address of the Java server
    fn address(&self) -> &str;

    /// Sets the address of the Java server
    fn set_address(&mut self, address: String);

    /// The port of the Java server
    fn port(&self) -> u16;

    /// Sets the port of the Java server
    fn set_port(&mut self, port: u16);

    /// Whether to forward hostname
    ///
    /// Intentionally always returns true for integrated plugin mode - matches Java's
    /// `GeyserPluginConfig` default, since there's no need to worry about suspicious
    /// behavior flagging the server when running as an integrated plugin. This trait
    /// itself is only relevant to plugin-mode configuration, which is out of this
    /// port's scope (Standalone Mode Only, see root CLAUDE.md) - kept as a type-level
    /// compatibility shim, never instantiated in the standalone entry point.
    fn forward_hostname(&self) -> bool {
        true
    }
}
