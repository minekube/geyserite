//! Version checking utilities
//!
//! Ported from: org/geysermc/geyser/util/VersionCheckUtils.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/VersionCheckUtils.java

/// Utilities for checking Geyser version and updates
pub struct VersionCheckUtils;

impl VersionCheckUtils {
    /// Current Geyser version
    pub fn get_version() -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    /// Checks if a new version is available
    pub fn check_for_updates() -> Option<String> {
        // TODO: Query GitHub releases API
        // - Compare current version with latest release
        // - Return latest version string if newer
        None
    }

    /// Compares two version strings
    pub fn is_newer_version(_current: &str, _latest: &str) -> bool {
        // TODO: Parse semantic versions and compare
        false
    }

    /// Gets the build information
    pub fn get_build_info() -> String {
        let git_hash = option_env!("GIT_HASH").unwrap_or("unknown");
        format!(
            "Geyserite {} ({})",
            Self::get_version(),
            git_hash
        )
    }
}
