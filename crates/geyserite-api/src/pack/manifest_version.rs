//! Resource pack manifest version
//!
//! TODO: Port from ResourcePackManifest.java when pack system is complete

/// Resource pack manifest version stub
///
/// TODO: Port proper version struct from Java when pack system is complete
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
