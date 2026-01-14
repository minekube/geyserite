//! Remote configuration for detached Java server
//!
//! Ported from: org/geysermc/geyser/configuration/GeyserRemoteConfig.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/configuration/GeyserRemoteConfig.java

use super::{GeyserConfig, JavaConfig};

/// Used for any instance where the Java server is detached from Geyser
pub trait GeyserRemoteConfig: GeyserConfig {
    /// Returns the remote Java server configuration
    fn java(&self) -> &dyn RemoteConfig;
}

/// Remote Java server configuration
pub trait RemoteConfig: JavaConfig {
    /// The IP address of the Java Edition server
    ///
    /// Default: "127.0.0.1"
    fn address(&self) -> &str;

    /// The port of the Java Edition server
    ///
    /// Default: 25565
    /// Range: 0-65535
    fn port(&self) -> u16;

    /// Whether to forward the hostname that the Bedrock client used to connect
    /// over to the Java server.
    ///
    /// This is designed to be used for forced hosts on proxies.
    fn forward_hostname(&self) -> bool;
}
