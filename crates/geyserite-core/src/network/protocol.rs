//! Protocol version handling - manages supported Bedrock protocol versions
//!
//! Ported from: org/geysermc/geyser/network/GameProtocol.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GameProtocol.java
//!
//! Each Bedrock codec can accept multiple Minecraft version strings (patch releases
//! that don't change the wire protocol). Java's `SUPPORTED_BEDROCK_VERSIONS` is a flat
//! list of `MinecraftVersion` entries (one per alias string), and `DEFAULT_BEDROCK_VERSION`
//! is the *last* alias registered overall - not just the last codec's first alias.
//! Updated through fa95e7374/bccae77ab/ea2f51a80 (26.1, 26.2, 26.3 aliases for v924).

/// Protocol version info for a Bedrock version
#[derive(Debug, Clone)]
pub struct BedrockProtocol {
    /// Protocol version number (e.g., 686)
    pub protocol: i32,
    /// Minecraft version strings accepted for this protocol (e.g., `["26.0", "26.1"]`),
    /// in ascending order. The last entry is this codec's "canonical" version.
    pub minecraft_versions: &'static [&'static str],
}

/// All supported Bedrock protocol versions
/// Based on bedrock-rs available versions: v662, v671, v685, v686, v712, v729, v748, v766, v776, v786
pub static SUPPORTED_PROTOCOLS: &[BedrockProtocol] = &[
    BedrockProtocol {
        protocol: 662,
        minecraft_versions: &["1.20.70"],
    },
    BedrockProtocol {
        protocol: 671,
        minecraft_versions: &["1.20.80"],
    },
    BedrockProtocol {
        protocol: 685,
        minecraft_versions: &["1.21.0"],
    },
    BedrockProtocol {
        protocol: 686,
        minecraft_versions: &["1.21.2"],
    },
    BedrockProtocol {
        protocol: 712,
        minecraft_versions: &["1.21.20"],
    },
    BedrockProtocol {
        protocol: 729,
        minecraft_versions: &["1.21.30"],
    },
    BedrockProtocol {
        protocol: 748,
        minecraft_versions: &["1.21.40"],
    },
    BedrockProtocol {
        protocol: 766,
        minecraft_versions: &["1.21.44"],
    },
    BedrockProtocol {
        protocol: 776,
        minecraft_versions: &["1.21.50"],
    },
    BedrockProtocol {
        protocol: 786,
        minecraft_versions: &["1.21.60"],
    },
    BedrockProtocol {
        protocol: 800,
        minecraft_versions: &["1.21.80"],
    },
    BedrockProtocol {
        protocol: 818,
        minecraft_versions: &["1.21.90"],
    },
    BedrockProtocol {
        protocol: 819,
        minecraft_versions: &["1.21.93"],
    },
    BedrockProtocol {
        protocol: 827,
        minecraft_versions: &["1.21.100"],
    },
    BedrockProtocol {
        protocol: 844,
        minecraft_versions: &["1.21.111"],
    },
    BedrockProtocol {
        protocol: 859,
        minecraft_versions: &["1.21.120"],
    },
    BedrockProtocol {
        protocol: 860,
        minecraft_versions: &["1.21.124"],
    },
    BedrockProtocol {
        protocol: 898,
        minecraft_versions: &["1.21.130"],
    },
    BedrockProtocol {
        protocol: 924,
        minecraft_versions: &["26.0", "26.1", "26.2", "26.3"],
    },
];

/// Default (latest) protocol version
pub const DEFAULT_BEDROCK_PROTOCOL: i32 = 924;

/// Default (latest) Minecraft version string
///
/// Matches Java's `DEFAULT_BEDROCK_VERSION`: the last alias of the last registered codec.
pub const DEFAULT_BEDROCK_VERSION: &str = "26.3";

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
        .flat_map(|p| p.minecraft_versions.iter().copied())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Get the canonical (last-registered alias) Minecraft version string for a protocol version
pub fn version_string(protocol: i32) -> Option<&'static str> {
    get_protocol(protocol).and_then(|p| p.minecraft_versions.last().copied())
}

// Java Edition protocol support
// Based on MCProtocolLib version used by Geyser
//
// `JAVA_PROTOCOL_VERSION`/`JAVA_MINECRAFT_VERSION` used to be separately hardcoded constants
// here (a stale duplicate of `geyserite_protocol_java::minecraft_codec::{PROTOCOL_VERSION,
// MINECRAFT_VERSION}` - the real source of truth). That duplication was found to have already
// drifted (still "1.21.4"/769 after this port moved to protocol 774, and again after this port
// moved to protocol 775/26.1) and to be actively wrong for one live caller:
// `session_disconnect_listener.rs`'s outdated-server disconnect message, via `java_versions()`.
// The functions below now delegate to the real protocol crate directly instead of maintaining a
// second, drift-prone copy.

/// Get the supported Java Edition version strings
///
/// Based on GameProtocol.getJavaVersions() in Java Geyser
pub fn java_versions() -> Vec<&'static str> {
    vec![geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION]
}

/// Get the supported Java Edition protocol version
///
/// Based on GameProtocol.getJavaProtocolVersion() in Java
pub fn java_protocol_version() -> i32 {
    geyserite_protocol_java::minecraft_codec::PROTOCOL_VERSION
}

/// Get the supported Java Edition Minecraft version
///
/// Based on GameProtocol.getJavaMinecraftVersion() in Java
pub fn java_minecraft_version() -> &'static str {
    geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION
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
    fn test_version_string_picks_last_alias() {
        // Protocol 924 accepts multiple Minecraft version aliases (26.0-26.3);
        // version_string() should return the last (canonical) one, matching
        // Java's `MinecraftVersion` list semantics.
        assert_eq!(version_string(924), Some("26.3"));
        assert_eq!(DEFAULT_BEDROCK_VERSION, "26.3");
    }

    #[test]
    fn test_protocol_924_accepts_all_aliases() {
        // Client-reported protocol negotiation is purely numeric (see
        // handle_request_network_settings), so all these aliases resolve to
        // the same supported protocol.
        assert!(is_supported(924));
        let protocol = get_protocol(924).unwrap();
        assert_eq!(protocol.minecraft_versions, &["26.0", "26.1", "26.2", "26.3"]);
    }

    #[test]
    fn test_all_versions() {
        let versions = all_supported_versions();
        assert!(versions.contains("1.21.60"));
        assert!(versions.contains("1.20.70"));
        assert!(versions.contains("26.1"));
        assert!(versions.contains("26.2"));
        assert!(versions.contains("26.3"));
    }

    #[test]
    fn test_java_versions() {
        let versions = java_versions();
        assert!(!versions.is_empty());
        assert_eq!(versions[0], geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION);
    }

    #[test]
    fn test_java_protocol_version() {
        assert_eq!(
            java_protocol_version(),
            geyserite_protocol_java::minecraft_codec::PROTOCOL_VERSION
        );
    }
}
