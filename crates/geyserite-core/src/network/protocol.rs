//! Protocol version handling - manages supported Bedrock protocol versions
//!
//! Ported from: org/geysermc/geyser/network/GameProtocol.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GameProtocol.java

/// Protocol version info for a Bedrock version
#[derive(Debug, Clone)]
pub struct BedrockProtocol {
    /// Protocol version number (e.g., 686)
    pub protocol: i32,
    /// Minecraft version string (e.g., "1.21.50")
    pub minecraft_version: &'static str,
}

/// All supported Bedrock protocol versions
/// Based on bedrock-rs available versions: v662, v671, v685, v686, v712, v729, v748, v766, v776, v786
pub static SUPPORTED_PROTOCOLS: &[BedrockProtocol] = &[
    BedrockProtocol {
        protocol: 662,
        minecraft_version: "1.20.70",
    },
    BedrockProtocol {
        protocol: 671,
        minecraft_version: "1.20.80",
    },
    BedrockProtocol {
        protocol: 685,
        minecraft_version: "1.21.0",
    },
    BedrockProtocol {
        protocol: 686,
        minecraft_version: "1.21.2",
    },
    BedrockProtocol {
        protocol: 712,
        minecraft_version: "1.21.20",
    },
    BedrockProtocol {
        protocol: 729,
        minecraft_version: "1.21.30",
    },
    BedrockProtocol {
        protocol: 748,
        minecraft_version: "1.21.40",
    },
    BedrockProtocol {
        protocol: 766,
        minecraft_version: "1.21.44",
    },
    BedrockProtocol {
        protocol: 776,
        minecraft_version: "1.21.50",
    },
    BedrockProtocol {
        protocol: 786,
        minecraft_version: "1.21.60",
    },
    BedrockProtocol {
        protocol: 800,
        minecraft_version: "1.21.80",
    },
    BedrockProtocol {
        protocol: 818,
        minecraft_version: "1.21.90",
    },
    BedrockProtocol {
        protocol: 819,
        minecraft_version: "1.21.93",
    },
    BedrockProtocol {
        protocol: 827,
        minecraft_version: "1.21.100",
    },
    BedrockProtocol {
        protocol: 844,
        minecraft_version: "1.21.111",
    },
    BedrockProtocol {
        protocol: 859,
        minecraft_version: "1.21.120",
    },
    BedrockProtocol {
        protocol: 860,
        minecraft_version: "1.21.124",
    },
    BedrockProtocol {
        protocol: 898,
        minecraft_version: "1.21.130",
    },
    BedrockProtocol {
        protocol: 924,
        minecraft_version: "26.0",
    },
];

/// Default (latest) protocol version
pub const DEFAULT_BEDROCK_PROTOCOL: i32 = 924;

/// Default (latest) Minecraft version string
pub const DEFAULT_BEDROCK_VERSION: &str = "26.0";

/// Minimum supported protocol version
pub const MIN_BEDROCK_PROTOCOL: i32 = 662;

/// Get protocol info for a given version number
pub fn get_protocol(version: i32) -> Option<&'static BedrockProtocol> {
    SUPPORTED_PROTOCOLS.iter().find(|p| p.protocol == version)
}

/// Check if a protocol version is supported
pub fn is_supported(version: i32) -> bool {
    SUPPORTED_PROTOCOLS.iter().any(|p| p.protocol == version)
}

/// Get a string of all supported Bedrock versions
///
/// Based on GameProtocol.getAllSupportedBedrockVersions() in Java
pub fn all_supported_versions() -> String {
    SUPPORTED_PROTOCOLS
        .iter()
        .map(|p| p.minecraft_version)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Get the Minecraft version string for a protocol version
pub fn version_string(protocol: i32) -> Option<&'static str> {
    get_protocol(protocol).map(|p| p.minecraft_version)
}

// Java Edition protocol support
// Based on MCProtocolLib version used by Geyser

/// Supported Java Edition protocol version
pub const JAVA_PROTOCOL_VERSION: i32 = 769;

/// Supported Java Edition Minecraft version string
pub const JAVA_MINECRAFT_VERSION: &str = "1.21.4";

/// Get the supported Java Edition version strings
///
/// Based on GameProtocol.getJavaVersions() in Java Geyser
pub fn java_versions() -> Vec<&'static str> {
    vec![JAVA_MINECRAFT_VERSION]
}

/// Get the supported Java Edition protocol version
///
/// Based on GameProtocol.getJavaProtocolVersion() in Java
pub fn java_protocol_version() -> i32 {
    JAVA_PROTOCOL_VERSION
}

/// Get the supported Java Edition Minecraft version
///
/// Based on GameProtocol.getJavaMinecraftVersion() in Java
pub fn java_minecraft_version() -> &'static str {
    JAVA_MINECRAFT_VERSION
}

/// Get a string of all supported Java versions
///
/// Based on GameProtocol.getAllSupportedJavaVersions() in Java
pub fn all_supported_java_versions() -> String {
    java_versions().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_protocol_lookup() {
        assert!(is_supported(686));
        assert!(is_supported(786));
        assert!(!is_supported(999));
    }

    #[test]
    fn test_version_string() {
        assert_eq!(version_string(686), Some("1.21.2"));
        assert_eq!(version_string(999), None);
    }

    #[test]
    fn test_all_versions() {
        let versions = all_supported_versions();
        assert!(versions.contains("1.21.60"));
        assert!(versions.contains("1.20.70"));
    }

    #[test]
    fn test_java_versions() {
        let versions = java_versions();
        assert!(!versions.is_empty());
        assert_eq!(versions[0], "1.21.4");
    }

    #[test]
    fn test_java_protocol_version() {
        assert_eq!(java_protocol_version(), 769);
    }
}
