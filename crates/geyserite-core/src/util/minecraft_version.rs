//! Minecraft version representation
//!
//! Ported from: org/geysermc/geyser/api/util/MinecraftVersion.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/MinecraftVersion.java
//!
//! Represents a Minecraft version with version string and protocol version.

use std::fmt;

/// Represents a Minecraft version
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct MinecraftVersion {
    /// The version string (e.g., "1.21.1")
    version_string: String,
    /// The protocol version number
    protocol_version: i32,
}

impl MinecraftVersion {
    /// Create a new Minecraft version
    pub fn new(version_string: impl Into<String>, protocol_version: i32) -> Self {
        Self {
            version_string: version_string.into(),
            protocol_version,
        }
    }

    /// Get the version string (e.g., "1.21", "1.21.1")
    pub fn version_string(&self) -> &str {
        &self.version_string
    }

    /// Get the protocol version number
    pub fn protocol_version(&self) -> i32 {
        self.protocol_version
    }

    /// Parse version components (major, minor, patch)
    pub fn components(&self) -> Option<(u32, u32, u32)> {
        let parts: Vec<&str> = self.version_string.split('.').collect();
        match parts.len() {
            2 => {
                let major = parts[0].parse().ok()?;
                let minor = parts[1].parse().ok()?;
                Some((major, minor, 0))
            }
            3 => {
                let major = parts[0].parse().ok()?;
                let minor = parts[1].parse().ok()?;
                let patch = parts[2].parse().ok()?;
                Some((major, minor, patch))
            }
            _ => None,
        }
    }

    /// Check if this version is at least the given version
    pub fn is_at_least(&self, major: u32, minor: u32, patch: u32) -> bool {
        if let Some((self_major, self_minor, self_patch)) = self.components() {
            if self_major != major {
                return self_major > major;
            }
            if self_minor != minor {
                return self_minor > minor;
            }
            self_patch >= patch
        } else {
            false
        }
    }
}

impl fmt::Display for MinecraftVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (protocol {})", self.version_string, self.protocol_version)
    }
}

impl PartialOrd for MinecraftVersion {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for MinecraftVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.protocol_version.cmp(&other.protocol_version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new() {
        let version = MinecraftVersion::new("1.21.1", 768);
        assert_eq!(version.version_string(), "1.21.1");
        assert_eq!(version.protocol_version(), 768);
    }

    #[test]
    fn test_components() {
        let v1 = MinecraftVersion::new("1.21", 767);
        assert_eq!(v1.components(), Some((1, 21, 0)));

        let v2 = MinecraftVersion::new("1.21.1", 768);
        assert_eq!(v2.components(), Some((1, 21, 1)));

        let v3 = MinecraftVersion::new("1.21.22", 800);
        assert_eq!(v3.components(), Some((1, 21, 22)));
    }

    #[test]
    fn test_is_at_least() {
        let version = MinecraftVersion::new("1.21.1", 768);
        assert!(version.is_at_least(1, 20, 0));
        assert!(version.is_at_least(1, 21, 0));
        assert!(version.is_at_least(1, 21, 1));
        assert!(!version.is_at_least(1, 21, 2));
        assert!(!version.is_at_least(1, 22, 0));
    }

    #[test]
    fn test_ordering() {
        let v1 = MinecraftVersion::new("1.20", 765);
        let v2 = MinecraftVersion::new("1.21", 767);
        let v3 = MinecraftVersion::new("1.21.1", 768);

        assert!(v1 < v2);
        assert!(v2 < v3);
        assert!(v1 < v3);
    }
}
