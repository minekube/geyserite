//! Build data
//!
//! Ported from: org/geysermc/geyser/util/BuildData.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/BuildData.java

/// Build data for version information
///
/// Ported from: org/geysermc/geyser/util/BuildData.java
/// Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/util/BuildData.java
#[derive(Debug, Clone)]
pub struct BuildData {
    pub branch: String,
    pub commit: String,
    pub build_number: String,
    pub version: String,
}

impl BuildData {
    pub fn new(branch: String, commit: String, build_number: String, version: String) -> Self {
        Self {
            branch,
            commit,
            build_number,
            version,
        }
    }
}
