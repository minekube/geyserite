//! Java select known packs translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSelectKnownPacksTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSelectKnownPacksTranslator.java
//!
//! Handles known data pack selection during configuration phase.

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

/// Known pack IDs that we recognize
const KNOWN_PACK_IDS: &[&str] = &[
    "core",
    "trade_rebalance",
    "redstone_experiments",
    "minecart_improvements",
];

/// Supported Minecraft version for known packs
/// This should match the Java Edition version we're targeting
const SUPPORTED_MINECRAFT_VERSION: &str = "1.21.4";

/// A known data pack
#[derive(Debug, Clone)]
pub struct KnownPack {
    /// Namespace (usually "minecraft")
    pub namespace: String,
    /// Pack ID
    pub id: String,
    /// Version string
    pub version: String,
}

/// Java select known packs packet
#[derive(Debug, Clone)]
pub struct ClientboundSelectKnownPacksPacket {
    /// List of known packs the server has
    pub known_packs: Vec<KnownPack>,
}

/// Translator for Java select known packs packets
pub struct JavaSelectKnownPacksTranslator;

impl PacketTranslator<ClientboundSelectKnownPacksPacket> for JavaSelectKnownPacksTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSelectKnownPacksPacket) {
        // Filter to packs we recognize
        let mut recognized_packs = Vec::new();

        for pack in &packet.known_packs {
            if pack.namespace == "minecraft" && KNOWN_PACK_IDS.contains(&pack.id.as_str()) {
                // Check if version matches - we accept if version matches or if it's a newer version
                // (packs are generally backwards compatible)
                if pack.version == SUPPORTED_MINECRAFT_VERSION || version_is_compatible(&pack.version) {
                    recognized_packs.push(pack.clone());
                } else {
                    tracing::debug!(
                        "Skipping known pack {} - version {} doesn't match {}",
                        pack.id,
                        pack.version,
                        SUPPORTED_MINECRAFT_VERSION
                    );
                }
            }
        }

        tracing::debug!(
            "Selected {}/{} known packs: {:?}",
            recognized_packs.len(),
            packet.known_packs.len(),
            recognized_packs.iter().map(|p| &p.id).collect::<Vec<_>>()
        );

        // Send ServerboundSelectKnownPacks with recognized packs
        session.send_select_known_packs(recognized_packs);
    }
}

impl JavaSelectKnownPacksTranslator {
    pub fn new() -> Self {
        Self
    }
}

impl Default for JavaSelectKnownPacksTranslator {
    fn default() -> Self {
        Self::new()
    }
}

/// Check if a pack version is compatible with our supported version
///
/// We consider a version compatible if it's the same major.minor version
/// (e.g., 1.21.x versions are compatible with 1.21.4)
fn version_is_compatible(version: &str) -> bool {
    // Parse both versions to compare major.minor
    let supported_parts: Vec<&str> = SUPPORTED_MINECRAFT_VERSION.split('.').collect();
    let pack_parts: Vec<&str> = version.split('.').collect();

    // Must have at least major.minor
    if supported_parts.len() < 2 || pack_parts.len() < 2 {
        return false;
    }

    // Compare major and minor versions - same major.minor is compatible
    supported_parts[0] == pack_parts[0] && supported_parts[1] == pack_parts[1]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_creation() {
        let packet = ClientboundSelectKnownPacksPacket {
            known_packs: vec![KnownPack {
                namespace: "minecraft".to_string(),
                id: "core".to_string(),
                version: "1.21.4".to_string(),
            }],
        };
        assert_eq!(packet.known_packs.len(), 1);
    }

    #[test]
    fn test_known_pack_ids() {
        assert!(KNOWN_PACK_IDS.contains(&"core"));
        assert!(!KNOWN_PACK_IDS.contains(&"unknown"));
    }

    #[test]
    fn test_version_compatibility() {
        // Same version should be compatible
        assert!(version_is_compatible("1.21.4"));
        // Same major.minor should be compatible
        assert!(version_is_compatible("1.21.3"));
        assert!(version_is_compatible("1.21.5"));
        // Different minor version should not be compatible
        assert!(!version_is_compatible("1.20.4"));
        assert!(!version_is_compatible("1.22.0"));
        // Invalid versions should not be compatible
        assert!(!version_is_compatible("invalid"));
        assert!(!version_is_compatible("1"));
    }
}
