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
                // TODO: Also check version matches current Java version
                recognized_packs.push(pack.clone());
            }
        }

        tracing::debug!(
            "Selected {}/{} known packs",
            recognized_packs.len(),
            packet.known_packs.len()
        );

        // TODO: Send ServerboundSelectKnownPacks with recognized packs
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
}
