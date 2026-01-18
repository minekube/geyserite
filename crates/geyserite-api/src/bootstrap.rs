//! Geyser Bootstrap trait
//!
//! Ported from: org/geysermc/geyser/GeyserBootstrap.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/GeyserBootstrap.java

use crate::util::PlatformType;

/// Bootstrap interface for platform-specific initialization
///
/// Each platform (Standalone, Spigot, BungeeCord, etc.) provides its own
/// implementation of this trait to integrate Geyser with the platform.
pub trait GeyserBootstrap: Send + Sync {
    /// Gets the platform type this bootstrap is for
    fn platform_type(&self) -> PlatformType;

    /// Gets the Geyser data folder
    fn data_folder(&self) -> std::path::PathBuf;

    /// Gets the Geyser config folder
    fn config_folder(&self) -> std::path::PathBuf;

    /// Gets a resource from the bootstrap's resources (e.g., embedded files)
    fn get_resource(&self, name: &str) -> Result<Vec<u8>, String>;
}
