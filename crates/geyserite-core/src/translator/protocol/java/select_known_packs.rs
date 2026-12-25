//! Java Select Known Packs Translator
//!
//! Ported from: org/geysermc/geyser/translator/protocol/java/JavaSelectKnownPacksTranslator.java
//! Link: https://github.com/GeyserMC/Geyser/blob/master/core/src/main/java/org/geysermc/geyser/translator/protocol/java/JavaSelectKnownPacksTranslator.java

use geyserite_protocol_java::minecraft_codec::MINECRAFT_VERSION;
use geyserite_protocol_java::packets::clientbound::{ClientboundSelectKnownPacksPacket, KnownPackEntry};
use geyserite_protocol_java::packets::serverbound::ServerboundSelectKnownPacksPacket;

use crate::session::GeyserSession;
use crate::translator::PacketTranslator;

const KNOWN_PACK_IDS: &[&str] = &[
    "core",
    "trade_rebalance",
    "redstone_experiments",
    "minecart_improvements",
];

/// Tells the server which of its data packs are built in, so it doesn't send what is in them
pub struct JavaSelectKnownPacksTranslator;

impl PacketTranslator<ClientboundSelectKnownPacksPacket> for JavaSelectKnownPacksTranslator {
    fn translate(&self, session: &GeyserSession, packet: ClientboundSelectKnownPacksPacket) {
        let packs = built_in(packet.known_packs);
        session.send_java_packet(&ServerboundSelectKnownPacksPacket::new(packs));
    }
}

fn built_in(mut packs: Vec<KnownPackEntry>) -> Vec<KnownPackEntry> {
    packs.retain(|pack| {
        pack.namespace == "minecraft"
            && pack.version == MINECRAFT_VERSION
            && KNOWN_PACK_IDS.contains(&pack.id.as_str())
    });
    packs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_packs_of_this_version_are_known() {
        let pack = |namespace: &str, id: &str, version: &str| KnownPackEntry {
            namespace: namespace.to_string(),
            id: id.to_string(),
            version: version.to_string(),
        };
        let known = built_in(vec![
            pack("minecraft", "core", MINECRAFT_VERSION),
            pack("minecraft", "core", "26.1"),
            pack("minecraft", "unknown", MINECRAFT_VERSION),
            pack("other", "core", MINECRAFT_VERSION),
        ]);
        assert_eq!(known.len(), 1);
        assert_eq!((&*known[0].namespace, &*known[0].id, &*known[0].version), ("minecraft", "core", MINECRAFT_VERSION));
    }
}
