//! Platform type definitions
//!
//! Ported from: org/geysermc/geyser/api/util/PlatformType.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/api/src/main/java/org/geysermc/geyser/api/util/PlatformType.java
//!
//! Represents the platform Geyser is running on.

/// Represents the platform Geyser is running on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PlatformType {
    /// The name of the platform
    pub platform_name: String,
}

impl PlatformType {
    /// Create a new PlatformType with the given name
    pub fn new(platform_name: impl Into<String>) -> Self {
        Self {
            platform_name: platform_name.into(),
        }
    }

    /// Android platform (deprecated)
    pub fn android() -> Self {
        Self::new("Android")
    }

    /// BungeeCord platform
    pub fn bungeecord() -> Self {
        Self::new("BungeeCord")
    }

    /// Fabric platform
    pub fn fabric() -> Self {
        Self::new("Fabric")
    }

    /// NeoForge platform
    pub fn neoforge() -> Self {
        Self::new("NeoForge")
    }

    /// Spigot platform
    pub fn spigot() -> Self {
        Self::new("Spigot")
    }

    /// Sponge platform (deprecated)
    pub fn sponge() -> Self {
        Self::new("Sponge")
    }

    /// Standalone platform
    pub fn standalone() -> Self {
        Self::new("Standalone")
    }

    /// Velocity platform
    pub fn velocity() -> Self {
        Self::new("Velocity")
    }

    /// ViaProxy platform
    pub fn viaproxy() -> Self {
        Self::new("ViaProxy")
    }
}

impl Default for PlatformType {
    fn default() -> Self {
        Self::standalone()
    }
}

impl std::fmt::Display for PlatformType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.platform_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_platform_names() {
        assert_eq!(PlatformType::standalone().platform_name, "Standalone");
        assert_eq!(PlatformType::spigot().platform_name, "Spigot");
        assert_eq!(PlatformType::velocity().platform_name, "Velocity");
    }

    #[test]
    fn test_display() {
        assert_eq!(PlatformType::fabric().to_string(), "Fabric");
    }
}
