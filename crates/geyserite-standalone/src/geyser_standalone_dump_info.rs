//! Geyser standalone dump info
//!
//! Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneDumpInfo.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneDumpInfo.java

/// Geyser standalone dump information
///
/// Ported from: org/geysermc/geyser/platform/standalone/GeyserStandaloneDumpInfo.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/bootstrap/standalone/src/main/java/org/geysermc/geyser/platform/standalone/GeyserStandaloneDumpInfo.java
#[derive(Debug, Clone, serde::Serialize)]
pub struct GeyserStandaloneDumpInfo {
    pub os_name: String,
    pub os_version: String,
    pub java_version: String,
}

impl GeyserStandaloneDumpInfo {
    pub fn new() -> Self {
        Self {
            os_name: std::env::consts::OS.to_string(),
            os_version: "Unknown".to_string(),
            java_version: "N/A (Rust)".to_string(),
        }
    }
}

impl Default for GeyserStandaloneDumpInfo {
    fn default() -> Self {
        Self::new()
    }
}
