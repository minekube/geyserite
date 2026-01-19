//! Resource pack manifest version
//!
//! Ported from: org/geysermc/geyser/api/pack/ResourcePackManifest.java#Version
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/pack/ResourcePackManifest.java

/// Resource pack manifest version
///
/// Represents a version of a resource pack with major, minor, and patch components.
/// This matches Java's ResourcePackManifest.Version interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourcePackManifestVersion {
    /// Major version
    pub major: u32,
    /// Minor version
    pub minor: u32,
    /// Patch version
    pub patch: u32,
}

impl ResourcePackManifestVersion {
    /// Create a new manifest version
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl std::fmt::Display for ResourcePackManifestVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
