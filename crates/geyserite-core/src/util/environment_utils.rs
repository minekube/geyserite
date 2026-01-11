//! Environment utilities
//!
//! Ported from: org/geysermc/geyser/util/EnvironmentUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/EnvironmentUtils.java

/// Environment utilities for system detection
///
/// Ported from: org/geysermc/geyser/util/EnvironmentUtils.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/EnvironmentUtils.java
pub struct EnvironmentUtils;

impl EnvironmentUtils {
    pub fn is_windows() -> bool {
        std::env::consts::OS == "windows"
    }

    pub fn is_linux() -> bool {
        std::env::consts::OS == "linux"
    }

    pub fn is_mac() -> bool {
        std::env::consts::OS == "macos"
    }
}
