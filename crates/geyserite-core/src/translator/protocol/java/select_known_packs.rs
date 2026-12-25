//! Java select known packs translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSelectKnownPacksTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSelectKnownPacksTranslator.java
//!
//! Handles known data pack selection during configuration phase.

use geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION;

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
#[derive(Debug, Clone, PartialEq)]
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
        let recognized_packs = recognized_packs(&packet.known_packs);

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

/// The server doesn't send what is in these, so they have to be of exactly this version
fn recognized_packs(packs: &[KnownPack]) -> Vec<KnownPack> {
    packs
        .iter()
        .filter(|pack| pack.namespace == "minecraft" && pack.version == MINECRAFT_VERSION)
        .filter(|pack| KNOWN_PACK_IDS.contains(&pack.id.as_str()))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_packs_of_this_version_are_known() {
        let pack = |namespace: &str, id: &str, version: &str| KnownPack {
            namespace: namespace.to_string(),
            id: id.to_string(),
            version: version.to_string(),
        };
        let core = pack("minecraft", "core", MINECRAFT_VERSION);
        let packs = [
            core.clone(),
            pack("minecraft", "core", "26.1"),
            pack("minecraft", "unknown", MINECRAFT_VERSION),
            pack("other", "core", MINECRAFT_VERSION),
        ];
        assert_eq!(recognized_packs(&packs), [core]);
    }
}
