//! Utility types
//!
//! Ported from: org/geysermc/geyser/api/util/
//! Link: https://github.com/GeyserMC/Geyser/tree/master/api/src/main/java/org/geysermc/geyser/api/util

pub mod identifier;

pub use identifier::{Identifier, IdentifierError, DEFAULT_NAMESPACE};

/// Platform type for Geyser deployment
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlatformType {
    /// Standalone JAR/binary
    Standalone,
    /// Spigot/Paper plugin
    Spigot,
    /// BungeeCord plugin
    BungeeCord,
    /// Velocity plugin
    Velocity,
    /// Fabric mod
    Fabric,
    /// NeoForge mod
    NeoForge,
}

/// Minecraft version information
#[derive(Debug, Clone)]
pub struct MinecraftVersion {
    /// Protocol version number
    pub protocol_version: i32,
    /// Human-readable version string (e.g., "1.21.50")
    pub version_string: String,
}

impl MinecraftVersion {
    pub fn new(protocol_version: i32, version_string: impl Into<String>) -> Self {
        Self {
            protocol_version,
            version_string: version_string.into(),
        }
    }
}
