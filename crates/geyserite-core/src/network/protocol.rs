//! Protocol version handling - manages supported Bedrock protocol versions
//!
//! Ported from: org/geysermc/geyser/network/GameProtocol.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/network/GameProtocol.java
//!
//! Each Bedrock codec can accept multiple Minecraft version strings (patch releases
//! that don't change the wire protocol). Java's `SUPPORTED_BEDROCK_VERSIONS` is a flat
//! list of `MinecraftVersion` entries (one per alias string), and `DEFAULT_BEDROCK_VERSION`
//! is the *last* alias registered overall - not just the last codec's first alias.
//! Rows up to 2169 are those of Geyser `b2dab3c73`. 2193 is from `bbd7e6747`, 2225 and 2259 are from
//! `c1372cf`. Geyser dropped 924 to 1001 on the way, here they stay.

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
/// Strict ascending order, as in `GameProtocol`.
pub static SUPPORTED_PROTOCOLS: &[BedrockProtocol] = &[
    BedrockProtocol {
        protocol: 924,
        minecraft_versions: &["26.0", "26.1", "26.2", "26.3"],
    },
    BedrockProtocol {
        protocol: 944,
        minecraft_versions: &["26.10"],
    },
    BedrockProtocol {
        protocol: 975,
        minecraft_versions: &["26.20", "26.21", "26.22", "26.23"],
    },
    BedrockProtocol {
        protocol: 1001,
        minecraft_versions: &["26.30", "26.31", "26.32", "26.33", "26.34"],
    },
    BedrockProtocol {
        protocol: 2168,
        minecraft_versions: &["26.40", "26.41", "26.42", "26.43", "26.44"],
    },
    BedrockProtocol {
        protocol: 2169,
        minecraft_versions: &["26.45"],
    },
    BedrockProtocol {
        protocol: 2193,
        minecraft_versions: &["26.50", "26.51", "26.52"],
    },
    BedrockProtocol {
        protocol: 2225,
        minecraft_versions: &["26.60", "26.61", "26.62", "26.63", "26.64", "26.65", "26.66"],
    },
    BedrockProtocol {
        protocol: 2259,
        minecraft_versions: &["26.70", "26.71"],
    },
];

/// Default (latest) protocol version
pub const DEFAULT_BEDROCK_PROTOCOL: i32 = 2259;

/// Default (latest) Minecraft version string
///
/// Matches Java's `DEFAULT_BEDROCK_VERSION`: the last alias of the last registered codec.
pub const DEFAULT_BEDROCK_VERSION: &str = "26.71";

/// Minimum supported protocol version
pub const MIN_BEDROCK_PROTOCOL: i32 = 924;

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
    vec![
        geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION,
        "26.1.1",
        "26.1.2",
    ]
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
        assert!(is_supported(924));
        assert!(is_supported(1001));
        assert!(is_supported(2168));
        assert!(is_supported(2169));
        assert!(is_supported(2259));
        assert!(!is_supported(999));
    }

    #[test]
    fn test_version_string() {
        assert_eq!(version_string(975), Some("26.23"));
        assert_eq!(version_string(999), None);
    }

    #[test]
    fn test_version_string_picks_last_alias() {
        // The latest registered codec's final alias is the advertised default.
        assert_eq!(version_string(2168), Some("26.44"));
        assert_eq!(version_string(2169), Some("26.45"));
        assert_eq!(version_string(DEFAULT_BEDROCK_PROTOCOL), Some(DEFAULT_BEDROCK_VERSION));
        assert_eq!(SUPPORTED_PROTOCOLS.last().unwrap().protocol, DEFAULT_BEDROCK_PROTOCOL);
    }

    #[test]
    fn test_protocol_924_accepts_all_aliases() {
        // Client-reported protocol negotiation is purely numeric (see
        // handle_request_network_settings), so all these aliases resolve to
        // the same supported protocol.
        assert!(is_supported(924));
        let protocol = get_protocol(924).unwrap();
        assert_eq!(
            protocol.minecraft_versions,
            &["26.0", "26.1", "26.2", "26.3"]
        );
    }

    #[test]
    fn supported_protocol_table_matches_geyser() {
        // Geyser's GameProtocol registers these rows in this exact order. Keep
        // this complete value assertion rather than spot-checking aliases: the
        // listener advertisement and the unsupported-client message both
        // derive from this same table.
        let rows = SUPPORTED_PROTOCOLS
            .iter()
            .map(|entry| (entry.protocol, entry.minecraft_versions))
            .collect::<Vec<_>>();

        assert_eq!(
            rows,
            vec![
                (924, &["26.0", "26.1", "26.2", "26.3"] as &[_]),
                (944, &["26.10"]),
                (975, &["26.20", "26.21", "26.22", "26.23"]),
                (1001, &["26.30", "26.31", "26.32", "26.33", "26.34"]),
                (2168, &["26.40", "26.41", "26.42", "26.43", "26.44"]),
                (2169, &["26.45"]),
                (2193, &["26.50", "26.51", "26.52"]),
                (2225, &["26.60", "26.61", "26.62", "26.63", "26.64", "26.65", "26.66"]),
                (2259, &["26.70", "26.71"]),
            ]
        );
    }

    #[test]
    fn test_all_versions() {
        let versions = all_supported_versions();
        assert!(versions.contains("26.1"));
        assert!(versions.contains("26.2"));
        assert!(versions.contains("26.3"));
        assert!(versions.contains("26.10"));
        assert!(versions.contains("26.23"));
        assert!(versions.contains("26.33"));
        assert!(versions.contains("26.40"));
        assert!(versions.contains("26.44"));
        assert!(versions.contains("26.45"));
        assert!(versions.ends_with("26.70, 26.71"));
    }

    #[test]
    fn test_java_versions() {
        let versions = java_versions();
        assert!(!versions.is_empty());
        assert_eq!(
            versions[0],
            geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION
        );
        assert_eq!(versions, vec!["26.2", "26.1.1", "26.1.2"]);
    }

    #[test]
    fn test_java_protocol_version() {
        assert_eq!(
            java_protocol_version(),
            geyserite_protocol_java::minecraft_codec::PROTOCOL_VERSION
        );
    }
}
