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

    // TODO: Add more methods as needed when implementing bootstraps
}
